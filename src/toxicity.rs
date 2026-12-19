//! A small, side-specific baseline for the probability of a negative maker
//! markout 100 ms after a public print. It does not estimate fill probability.

use crate::markout::{Observation, Side};

/// Compare book imbalance alone with two additional signed flow features.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Predictors {
    Imbalance,
    ImbalanceAndFlow,
}

/// Inputs visible before the print. The score never needs its price or label.
#[derive(Clone, Copy, Debug)]
pub struct Pressure {
    /// Relative bid minus ask depth, in `[-1, 1]`.
    pub imbalance: f64,
    /// Best-level order flow over the preceding 100 ms.
    pub ofi_lots: i128,
    /// Aggressive buy lots minus sell lots over the same window.
    pub trade_flow_lots: i128,
}

impl From<&Observation> for Pressure {
    fn from(row: &Observation) -> Self {
        Self {
            imbalance: row.imbalance,
            ofi_lots: row.ofi_lots,
            trade_flow_lots: row.trade_flow_lots,
        }
    }
}

impl Pressure {
    fn inputs(self, predictors: Predictors) -> Result<[f64; 4], FitError> {
        if !(-1.0..=1.0).contains(&self.imbalance) {
            return Err(FitError::InvalidImbalance);
        }
        let mut x = [1.0, self.imbalance, 0.0, 0.0];
        if predictors == Predictors::ImbalanceAndFlow {
            x[2] = self.ofi_lots.signum() as f64;
            x[3] = self.trade_flow_lots.signum() as f64;
        }
        Ok(x)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FitError {
    /// Training requires at least one adverse and one non-adverse print on this side.
    MissingClass,
    InvalidImbalance,
}

/// Logistic regression on bounded inputs. Fit separately for each passive side
/// and information lag. The fitting routine allocates; scoring does not.
#[derive(Clone, Copy, Debug)]
pub struct ToxicityModel {
    maker: Side,
    predictors: Predictors,
    weights: [f64; 4],
    base_rate: f64,
}

fn probability(weights: [f64; 4], x: [f64; 4]) -> f64 {
    let score = weights[0] + weights[1] * x[1] + weights[2] * x[2] + weights[3] * x[3];
    1.0 / (1.0 + (-score).exp())
}

impl ToxicityModel {
    /// Fit only the requested side. Supply training observations only; split
    /// recordings before building windows, never randomize overlapping labels.
    pub fn fit(
        training: &[Observation],
        maker: Side,
        predictors: Predictors,
    ) -> Result<Self, FitError> {
        let mut rows = Vec::new();
        let mut negative = 0;
        for row in training.iter().filter(|r| r.maker == maker) {
            let x = Pressure::from(row).inputs(predictors)?;
            let y = usize::from(row.markout_x2[1] < 0);
            negative += y;
            rows.push((x, y as f64));
        }
        if negative == 0 || negative == rows.len() {
            return Err(FitError::MissingClass);
        }
        let n = rows.len() as f64;
        let base_rate = negative as f64 / n;
        let mut weights = [0.0; 4];
        // Fixed-budget batch gradient descent on mean log loss, plus L2 on
        // slopes only. No standardization, early stopping or holdout tuning.
        for _ in 0..80 {
            let mut gradient = [0.0; 4];
            for &(x, y) in &rows {
                let error = probability(weights, x) - y;
                for j in 0..4 {
                    gradient[j] += error * x[j];
                }
            }
            for j in 0..4 {
                let penalty = if j == 0 { 0.0 } else { 0.01 * weights[j] };
                weights[j] -= 0.8 * (gradient[j] / n + penalty);
            }
        }
        Ok(Self {
            maker,
            predictors,
            weights,
            base_rate,
        })
    }

    pub fn maker(&self) -> Side {
        self.maker
    }

    /// Constant-probability baseline from the same training observations.
    pub fn base_rate(&self) -> f64 {
        self.base_rate
    }

    /// P(negative 100 ms markout | a public print on this maker side, inputs).
    pub fn predict(&self, pressure: Pressure) -> Result<f64, FitError> {
        Ok(probability(self.weights, pressure.inputs(self.predictors)?))
    }
}
