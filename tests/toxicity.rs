#![cfg(feature = "std")]

use rattle_mm::{
    markout::{Observation, Side},
    toxicity::{FitError, Predictors, Pressure, ToxicityModel},
};

fn row(maker: Side, flow: i128, mark: i64) -> Observation {
    Observation {
        trade_us: 1_000_000,
        maker,
        imbalance: 0.0,
        ofi_lots: flow,
        trade_flow_lots: 0,
        // The 10 ms and 1 s outcomes deliberately oppose the 100 ms label.
        markout_x2: [-mark, mark, -mark],
    }
}

#[test]
fn scores_pressure_without_trade_or_label_and_separates_passive_sides() {
    let training = [
        row(Side::Buy, -3, -1),
        row(Side::Buy, 5, 1),
        row(Side::Sell, -3, 1),
        row(Side::Sell, 5, -1),
    ];
    let pressure = Pressure::from(&training[0]);
    let buy = ToxicityModel::fit(&training, Side::Buy, Predictors::ImbalanceAndFlow).unwrap();
    let sell = ToxicityModel::fit(&training, Side::Sell, Predictors::ImbalanceAndFlow).unwrap();
    let obi = ToxicityModel::fit(&training, Side::Buy, Predictors::Imbalance).unwrap();
    assert_eq!(buy.base_rate(), 0.5);
    assert_eq!(obi.predict(pressure), Ok(0.5));
    assert!(buy.predict(pressure).unwrap() > 0.9);
    assert!(sell.predict(pressure).unwrap() < 0.1);
    assert_eq!(
        buy.predict(pressure),
        buy.predict(Pressure::from(&row(Side::Sell, i128::MIN, 0)))
    );
}

#[test]
fn baseline_uses_only_requested_side_and_zero_is_not_adverse() {
    let mut training = [row(Side::Buy, 0, -1); 4];
    training[2].markout_x2[1] = 0;
    training[3].maker = Side::Sell;
    let model = ToxicityModel::fit(&training, Side::Buy, Predictors::Imbalance).unwrap();
    assert_eq!(model.base_rate(), 2.0 / 3.0);
    let p = model.predict(Pressure::from(&training[0])).unwrap();
    assert!((p - model.base_rate()).abs() < 1e-5);
}

#[test]
fn refuses_one_class_missing_sides_and_invalid_features() {
    let mut training = [row(Side::Buy, -1, -1), row(Side::Buy, 1, 1)];
    let fit = |rows: &[Observation]| ToxicityModel::fit(rows, Side::Buy, Predictors::Imbalance);
    for rows in [&training[..0], &training[..1], &training[1..]] {
        assert_eq!(fit(rows).unwrap_err(), FitError::MissingClass);
    }
    let model = fit(&training).unwrap();
    for value in [f64::NAN, f64::INFINITY, -1.01, 1.01] {
        training[0].imbalance = value;
        assert_eq!(fit(&training).unwrap_err(), FitError::InvalidImbalance);
        assert_eq!(
            model.predict(Pressure::from(&training[0])),
            Err(FitError::InvalidImbalance)
        );
    }
}
