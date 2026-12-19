//! Exact top-of-book features, allocation-free [quoting] and a pre-trade [guard].
//! Prices are positive integer ticks; quantities are positive integer lots.
//!
//! ```
//! use rattle_mm::Book;
//!
//! let book = Book::new(100, 9, 101, 1).unwrap();
//! let f = book.features();
//! assert_eq!(f.spread, 1);
//! assert_eq!(f.mid(), 100.5);
//! assert_eq!(f.imbalance(), 0.8);
//! assert_eq!(f.weighted_mid(), 100.9);
//! ```
#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]

use core::cmp::Ordering;

pub mod guard;
#[cfg(feature = "std")]
pub mod markout;
pub mod quoting;
#[cfg(feature = "std")]
pub mod toxicity;

/// One validated, two-sided snapshot. Missing sides and auctions are out of scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Book {
    bid: u32,
    bid_size: u32,
    ask: u32,
    ask_size: u32,
}

/// Why a raw update cannot be used as a continuous-market snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BookError {
    /// At least one price is zero.
    ZeroPrice,
    /// The best bid equals or exceeds the best ask.
    NotOpen,
    /// At least one side has no displayed lots.
    EmptySide,
}

impl Book {
    /// Arguments are grouped by side: bid price, bid lots, ask price, ask lots.
    #[inline]
    pub fn new(bid: u32, bid_size: u32, ask: u32, ask_size: u32) -> Result<Self, BookError> {
        if bid == 0 || ask == 0 {
            return Err(BookError::ZeroPrice);
        }
        if bid >= ask {
            return Err(BookError::NotOpen);
        }
        if bid_size == 0 || ask_size == 0 {
            return Err(BookError::EmptySide);
        }
        Ok(Self {
            bid,
            bid_size,
            ask,
            ask_size,
        })
    }

    /// Compute all four features without division or floating-point rounding.
    #[inline]
    pub fn features(self) -> Features {
        let spread = self.ask - self.bid;
        Features {
            mid_x2: u64::from(self.bid) + u64::from(self.ask),
            spread,
            depth: u64::from(self.bid_size) + u64::from(self.ask_size),
            imbalance_num: i64::from(self.bid_size) - i64::from(self.ask_size),
            // The full cross-price numerator may need 65 bits. The offset only
            // multiplies two u32 values, so it always fits in a u64.
            weighted_offset_num: u64::from(spread) * u64::from(self.bid_size),
        }
    }

    /// Signed best-level order flow in lots for one consecutive update.
    /// Positive means net buying pressure. Do not span feed gaps or instruments.
    #[inline]
    pub fn ofi_since(self, previous: Self) -> i64 {
        let bid = match self.bid.cmp(&previous.bid) {
            Ordering::Greater => i64::from(self.bid_size),
            Ordering::Equal => i64::from(self.bid_size) - i64::from(previous.bid_size),
            Ordering::Less => -i64::from(previous.bid_size),
        };
        let ask = match self.ask.cmp(&previous.ask) {
            Ordering::Less => i64::from(self.ask_size),
            Ordering::Equal => i64::from(self.ask_size) - i64::from(previous.ask_size),
            Ordering::Greater => -i64::from(previous.ask_size),
        };
        bid - ask
    }
}

/// Unrounded outputs. Both ratios share the same strictly positive denominator.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Features {
    /// Twice the midpoint, in ticks (preserves half-ticks).
    pub mid_x2: u64,
    /// Ask minus bid, in ticks.
    pub spread: u32,
    /// Total displayed lots at the two best prices.
    pub depth: u64,
    /// Bid lots minus ask lots. Divide by `depth` for imbalance.
    pub imbalance_num: i64,
    /// Spread times bid lots. Divide by `depth` for the offset above the bid.
    pub weighted_offset_num: u64,
}

impl Features {
    /// Midpoint in ticks, exact for all supported inputs.
    #[inline]
    pub fn mid(&self) -> f64 {
        self.mid_x2 as f64 * 0.5
    }

    /// Relative displayed size imbalance (positive for a heavier bid).
    #[inline]
    pub fn imbalance(&self) -> f64 {
        self.imbalance_num as f64 / self.depth as f64
    }

    /// Depth-weighted midpoint in ticks, rounded to floating-point precision.
    /// This is a snapshot statistic, not a forecast or an executable price.
    #[inline]
    pub fn weighted_mid(&self) -> f64 {
        let bid = (self.mid_x2 as f64 - f64::from(self.spread)) * 0.5;
        bid + self.weighted_offset_num as f64 / self.depth as f64
    }
}
