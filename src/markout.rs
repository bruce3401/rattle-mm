//! Offline adverse-selection measurements for one spot instrument.
//!
//! All times are **receipt** times in microseconds on one clock. A public print
//! tells us what price traded, not whether our order would have filled. Start a
//! fresh tape at a known feed break or a change in tick or lot units.

use crate::Book;

/// Observation horizons, in the same order as [`Observation::markout_x2`].
pub const HORIZONS_US: [u64; 3] = [10_000, 100_000, 1_000_000];
const LAG_US: u64 = 1_000;
const WINDOW_US: u64 = 100_000;
const MAX_BOOK_GAP_US: u64 = 500_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TapeError {
    OutOfOrder,
    InvalidTrade,
}

/// One eligible trade. The features precede the print; the marks are labels
/// and must never be used to make the quoting decision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Observation {
    pub trade_us: u64,
    /// Passive side, opposite the trade's aggressor.
    pub maker: Side,
    /// Relative bid minus ask size at the last pre-cutoff book.
    pub imbalance: f64,
    /// Sum of best-level OFI increments over the pre-cutoff window.
    pub ofi_lots: i128,
    /// Aggressive buy lots minus aggressive sell lots over the same window.
    pub trade_flow_lots: i128,
    /// Twice the maker's gross markout in ticks. Negative is adverse.
    pub markout_x2: [i64; 3],
}

struct Snapshot {
    us: u64,
    book: Book,
    segment_start: usize,
    ofi: i128,
}

struct Trade {
    us: u64,
    maker: Side,
    price: u32,
    flow: i128,
}

/// Append-only, in-memory research tape. Push both streams in nondecreasing
/// order; ties preserve input order. Prefix totals avoid rescanning each window.
#[derive(Default)]
pub struct Tape {
    last_us: u64,
    books: Vec<Snapshot>,
    trades: Vec<Trade>,
}

impl Tape {
    pub fn push_book(&mut self, us: u64, book: Book) -> Result<(), TapeError> {
        if us < self.last_us {
            return Err(TapeError::OutOfOrder);
        }
        let (segment_start, ofi) = match self.books.last() {
            Some(prev) if us - prev.us <= MAX_BOOK_GAP_US => (
                prev.segment_start,
                prev.ofi + i128::from(book.ofi_since(prev.book)),
            ),
            _ => (self.books.len(), 0),
        };
        self.books.push(Snapshot {
            us,
            book,
            segment_start,
            ofi,
        });
        self.last_us = us;
        Ok(())
    }

    /// `aggressor` is the liquidity taker. Price and size are integer ticks and lots.
    pub fn push_trade(
        &mut self,
        us: u64,
        aggressor: Side,
        price: u32,
        lots: u32,
    ) -> Result<(), TapeError> {
        if us < self.last_us {
            return Err(TapeError::OutOfOrder);
        }
        if price == 0 || lots == 0 {
            return Err(TapeError::InvalidTrade);
        }
        let (maker, signed) = match aggressor {
            Side::Buy => (Side::Sell, i128::from(lots)),
            Side::Sell => (Side::Buy, -i128::from(lots)),
        };
        let flow = self.trades.last().map_or(0, |t| t.flow) + signed;
        self.trades.push(Trade {
            us,
            maker,
            price,
            flow,
        });
        self.last_us = us;
        Ok(())
    }

    pub fn trade_count(&self) -> usize {
        self.trades.len()
    }

    /// For a print at `t`, use signals in `[t-101ms, t-1ms)` and the last
    /// midpoint at or before each target time. Require one uninterrupted book
    /// segment (no gap over 500ms) from the pre-window seed through `t+1s`.
    /// All horizons therefore use the same trades, without extrapolating at EOF.
    pub fn observations(&self) -> impl Iterator<Item = Observation> + '_ {
        self.observations_with(LAG_US, None)
    }

    /// Use the 100ms feature window ending strictly before `t - lag_us`.
    /// Markout horizons remain relative to the print time `t`.
    ///
    /// With `Some(gap)`, retain only the first print of each same-aggressor
    /// run with adjacent receipt times at most `gap` microseconds apart.
    /// Runs are determined before eligibility checks. Every print still
    /// contributes to historical flow. `None` keeps all eligible prints.
    pub fn observations_with(
        &self,
        lag_us: u64,
        burst_gap_us: Option<u64>,
    ) -> impl Iterator<Item = Observation> + '_ {
        self.trades.iter().enumerate().filter_map(move |(i, t)| {
            if let (Some(gap), Some(prev)) = (burst_gap_us, self.trades[..i].last()) {
                if t.maker == prev.maker && t.us - prev.us <= gap {
                    return None;
                }
            }
            self.observe(t, lag_us)
        })
    }

    fn flow_before(&self, us: u64) -> i128 {
        let end = self.trades.partition_point(|t| t.us < us);
        self.trades[..end].last().map_or(0, |t| t.flow)
    }

    fn observe(&self, trade: &Trade, lag_us: u64) -> Option<Observation> {
        let cutoff = trade.us.checked_sub(lag_us)?;
        let start = cutoff.checked_sub(WINDOW_US)?;
        let through = trade.us.checked_add(HORIZONS_US[2])?;
        let seed = self
            .books
            .partition_point(|b| b.us < start)
            .checked_sub(1)?;
        let coverage = self.books.partition_point(|b| b.us < through);
        if self.books.get(coverage)?.segment_start > seed {
            return None;
        }

        let before = self.books.partition_point(|b| b.us < cutoff);
        let decision = &self.books[before - 1]; // The seed is strictly earlier.
        let markout_x2 = HORIZONS_US.map(|h| {
            // The coverage check bounds t+h; the seed guarantees end > 0.
            let end = self.books.partition_point(|b| b.us <= trade.us + h);
            let mid_x2 = self.books[end - 1].book.features().mid_x2 as i64;
            let delta = mid_x2 - 2 * i64::from(trade.price);
            match trade.maker {
                Side::Buy => delta,
                Side::Sell => -delta,
            }
        });
        Some(Observation {
            trade_us: trade.us,
            maker: trade.maker,
            imbalance: decision.book.features().imbalance(),
            ofi_lots: decision.ofi - self.books[seed].ofi,
            trade_flow_lots: self.flow_before(cutoff) - self.flow_before(start),
            markout_x2,
        })
    }
}
