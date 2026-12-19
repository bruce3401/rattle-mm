//! Continuous, unrounded quotes in ticks. A model does not enforce inventory
//! limits, check the opposite touch or decide whether an order should be sent.
//!
//! ```
//! use rattle_mm::quoting::Quoter;
//!
//! let model = Quoter::from_coefficients(1.5, 0.25).unwrap();
//! let prices = model.quote(100.0, 2).unwrap();
//! assert_eq!((prices.bid, prices.ask), (98.0, 101.0));
//! ```

/// A rejected model or quote. Do not substitute a stale quote on error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuoteError {
    /// A parameter is nonfinite or outside the model's domain.
    InvalidParameters,
    /// The fair price is not finite and strictly positive.
    InvalidFairPrice,
    /// Coefficients are out of range, or prices are not finite, positive and ordered.
    OutOfRange,
}

/// Theoretical prices in ticks, before any exchange or risk checks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quote {
    pub bid: f64,
    pub ask: f64,
}

/// Reusable half-spread and inventory sensitivity, with no per-event calibration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quoter {
    half_spread: f64,
    skew: f64,
}

impl Quoter {
    /// Fixed half-spread in ticks, independent of inventory.
    pub fn fixed(half_spread: f64) -> Result<Self, QuoteError> {
        Self::from_coefficients(half_spread, 0.0)
    }

    /// Use a positive half-spread (ticks) and nonnegative skew (ticks/lot).
    /// This also accepts coefficients prepared offline for `no_std` consumers.
    pub fn from_coefficients(half_spread: f64, skew: f64) -> Result<Self, QuoteError> {
        if !half_spread.is_finite() || half_spread <= 0.0 || !skew.is_finite() || skew < 0.0 {
            return Err(QuoteError::InvalidParameters);
        }
        Ok(Self { half_spread, skew })
    }

    /// Reprice around a fair value in ticks. Positive inventory means long lots.
    #[inline]
    pub fn quote(self, fair: f64, inventory: i32) -> Result<Quote, QuoteError> {
        if !fair.is_finite() || fair <= 0.0 {
            return Err(QuoteError::InvalidFairPrice);
        }
        let center = fair - f64::from(inventory) * self.skew;
        let bid = center - self.half_spread;
        let ask = center + self.half_spread;
        // A positive theoretical width can disappear at floating-point precision.
        if !(0.0 < bid && bid < ask && ask.is_finite()) {
            return Err(QuoteError::OutOfRange);
        }
        Ok(Quote { bid, ask })
    }
}

/// Zero-drift, one-lot GLFT asymptotic approximation, with symmetric intensity
/// `A exp(-k δ)` at distance `δ` ticks. See [GLFT §4](https://arxiv.org/html/1105.3115v5#S4).
#[cfg(feature = "std")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glft {
    /// A: one-lot arrivals per second at zero distance, strictly positive.
    pub arrival_rate: f64,
    /// k: intensity decay per tick, strictly positive.
    pub decay: f64,
    /// γ: risk aversion per tick of one-lot P&L, strictly positive.
    pub risk_aversion: f64,
    /// σ: absolute price volatility in ticks per square-root second, nonnegative.
    pub volatility: f64,
}

#[cfg(feature = "std")]
impl Glft {
    /// Prepare once per parameter change. This does not fit parameters to data.
    pub fn prepare(self) -> Result<Quoter, QuoteError> {
        let Self {
            arrival_rate: a,
            decay: k,
            risk_aversion: gamma,
            volatility: sigma,
        } = self;
        if ![a, k, gamma].iter().all(|x| x.is_finite() && *x > 0.0)
            || !sigma.is_finite()
            || sigma < 0.0
        {
            return Err(QuoteError::InvalidParameters);
        }

        let ratio = gamma / k;
        if !ratio.is_normal() {
            return Err(QuoteError::OutOfRange);
        }
        let log = ratio.ln_1p();
        let base = log / gamma;
        // Work in log space to avoid overflowing the power or squaring sigma.
        // (1 + 1/ratio) * ln(1 + ratio) = log + log/ratio.
        let skew = if sigma == 0.0 {
            0.0
        } else {
            let log_variance = ratio.ln() - a.ln() - core::f64::consts::LN_2 + log + log / ratio;
            (sigma.ln() + 0.5 * log_variance).exp()
        };
        if base == 0.0 || (sigma > 0.0 && skew == 0.0) {
            return Err(QuoteError::OutOfRange);
        }
        Quoter::from_coefficients(base + 0.5 * skew, skew).map_err(|_| QuoteError::OutOfRange)
    }
}
