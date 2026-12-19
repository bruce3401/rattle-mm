//! Stateless pre-trade checks for a single instrument, independent of the pricing model.
//!
//! Use one consistent book and exposure snapshot. Reserve every accepted order
//! before evaluating another request. Sending a cancel does **not** free capacity.
//! This cannot guarantee post-only execution against a moving exchange book.
//!
//! ```
//! use rattle_mm::{Book, guard::{Exposure, Lots, QuoteGuard}, quoting::Quote};
//!
//! let guard = QuoteGuard::new(1, 10).unwrap();
//! let book = Book::new(99, 8, 101, 7).unwrap();
//! let exposure = Exposure {
//!     position: 6,
//!     working: Lots { buy: 2, sell: 0 },
//!     canceling: Lots { buy: 1, sell: 0 },
//! };
//! let raw = Quote { bid: 99.75, ask: 100.25 };
//! let out = guard.apply(book, raw, exposure, Lots { buy: 5, sell: 5 }).unwrap();
//! let bid = out.bid.unwrap();
//! assert_eq!((bid.price, bid.lots), (99, 1)); // 10 - 6 - 2 - 1
//! assert_eq!(out.ask.unwrap().lots, 5);
//! ```

use crate::{quoting::Quote, Book};

/// Unsigned quantities in lots, never netted across sides.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Lots {
    pub buy: u32,
    pub sell: u32,
}

/// Each outstanding lot belongs in exactly one bucket. Count remaining sizes,
/// not original sizes. Include submissions awaiting acknowledgement.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Exposure {
    /// Filled position in lots, positive for a long position.
    pub position: i32,
    /// Potentially fillable orders **excluding** those in `canceling`.
    pub working: Lots,
    /// Orders awaiting final cancellation, still potentially fillable.
    pub canceling: Lots,
}

/// A proposed limit price in the book's base ticks and a positive size in lots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LimitOrder {
    pub price: u32,
    pub lots: u32,
}

/// A missing side means no **new** order. It does not cancel an existing order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GuardedQuote {
    pub bid: Option<LimitOrder>,
    pub ask: Option<LimitOrder>,
}

/// The entire request is rejected on error, even for a one-sided request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GuardError {
    /// Zero tick size or negative absolute position limit.
    InvalidConfig,
    /// A best price is not on the configured grid.
    OffGridBook,
    /// Nonfinite, nonpositive, locked or crossed raw prices.
    InvalidQuote,
    /// Outward rounding would leave the positive `u32` price domain.
    PriceOutOfRange,
    /// A rounded price touches or crosses the opposite best price.
    WouldTake,
    /// Filled or already reserved exposure can breach the limit.
    ExposureExceeded,
}

/// An integer price grid and a symmetric inventory bound in lots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuoteGuard {
    tick_size: u32,
    max_position: i32,
}

impl QuoteGuard {
    /// `tick_size` is the number of base ticks per allowed price step. Use 1
    /// if prices are already denominated in venue ticks. A zero limit allows
    /// no outstanding or new exposure.
    pub fn new(tick_size: u32, max_position: i32) -> Result<Self, GuardError> {
        if tick_size == 0 || max_position < 0 {
            return Err(GuardError::InvalidConfig);
        }
        Ok(Self {
            tick_size,
            max_position,
        })
    }

    /// Check both prices, then independently clip each new size to worst-case
    /// capacity. No state is mutated. The caller must serialize reservations.
    #[inline]
    pub fn apply(
        self,
        book: Book,
        raw: Quote,
        exposure: Exposure,
        requested: Lots,
    ) -> Result<GuardedQuote, GuardError> {
        if !book.bid.is_multiple_of(self.tick_size) || !book.ask.is_multiple_of(self.tick_size) {
            return Err(GuardError::OffGridBook);
        }
        let (bid, ask) = self.round_outward(raw)?;
        if bid >= book.ask || ask <= book.bid {
            return Err(GuardError::WouldTake);
        }

        // Widen before *any* arithmetic: even i32::MIN and two u32::MAX
        // reservations per side are representable in these signed budgets.
        let limit = i64::from(self.max_position);
        let position = i64::from(exposure.position);
        let buy_room =
            limit - position - i64::from(exposure.working.buy) - i64::from(exposure.canceling.buy);
        let sell_room = limit + position
            - i64::from(exposure.working.sell)
            - i64::from(exposure.canceling.sell);
        Ok(GuardedQuote {
            bid: clipped_order(bid, requested.buy, buy_room)?,
            ask: clipped_order(ask, requested.sell, sell_room)?,
        })
    }

    #[inline]
    fn round_outward(self, raw: Quote) -> Result<(u32, u32), GuardError> {
        if !(0.0 < raw.bid && raw.bid < raw.ask && raw.ask.is_finite()) {
            return Err(GuardError::InvalidQuote);
        }
        if raw.ask > f64::from(u32::MAX) {
            return Err(GuardError::PriceOutOfRange);
        }

        // Both casts now truncate in range. Avoid floating-point division
        // near a grid boundary: every u32 converts exactly back to f64.
        let floor = |price: u32| price - price % self.tick_size;
        let bid = floor(raw.bid as u32);
        let mut ask = floor(raw.ask as u32);
        if f64::from(ask) < raw.ask {
            ask = ask
                .checked_add(self.tick_size)
                .ok_or(GuardError::PriceOutOfRange)?;
        }
        if bid == 0 {
            return Err(GuardError::PriceOutOfRange);
        }
        Ok((bid, ask))
    }
}

#[inline]
fn clipped_order(price: u32, requested: u32, room: i64) -> Result<Option<LimitOrder>, GuardError> {
    let available = u32::try_from(room).map_err(|_| GuardError::ExposureExceeded)?;
    let lots = requested.min(available);
    Ok((lots > 0).then_some(LimitOrder { price, lots }))
}
