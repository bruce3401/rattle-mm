use rattle_mm::quoting::Quoter;

const INVALID_POSITIVE: [f64; 5] = [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

#[test]
fn fixed_preserves_fractional_ticks_and_ignores_inventory() {
    let model = Quoter::fixed(0.375).unwrap();
    for inventory in [i32::MIN, 0, i32::MAX] {
        let quote = model.quote(100.25, inventory).unwrap();
        assert_eq!((quote.bid, quote.ask), (99.875, 100.625));
    }
}

#[test]
fn rejects_invalid_spreads_fair_prices_and_outputs() {
    let model = Quoter::fixed(1.0).unwrap();
    for x in INVALID_POSITIVE {
        assert!(Quoter::fixed(x).is_err(), "half_spread={x}");
        assert!(model.quote(x, 0).is_err(), "fair={x}");
    }
    assert!(model.quote(1.0, 0).is_err()); // zero bid
    assert!(model.quote(0.5, 0).is_err()); // negative bid
    assert!(model.quote(f64::MAX, 0).is_err()); // bid and ask round to the same value
    let wide = Quoter::fixed(1e308).unwrap();
    assert!(wide.quote(1.5e308, 0).is_err()); // finite positive bid, infinite ask
}

#[cfg(feature = "std")]
mod glft {
    use super::INVALID_POSITIVE;
    use rattle_mm::quoting::Glft;
    use std::f64::consts::LN_2;

    const BASE: Glft = Glft {
        arrival_rate: 2.0,
        decay: 1.0,
        risk_aversion: 1.0,
        volatility: 2.0,
    };

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-12, "{actual} != {expected}");
    }

    #[test]
    fn inventory_shifts_both_sides_by_two_ticks_per_lot() {
        // GLFT §4 (arXiv:1105.3115v5): sqrt(α/η) = 2, half-spread = ln(2) + 1.
        let model = BASE.prepare().unwrap();
        for (inventory, center) in [(-2, 104.0), (0, 100.0), (1, 98.0), (2, 96.0)] {
            let quote = model.quote(100.0, inventory).unwrap();
            close(quote.bid, center - 1.0 - LN_2);
            close(quote.ask, center + 1.0 + LN_2);
        }
    }

    #[test]
    fn short_inventory_matches_direct_power_formula() {
        let params = Glft {
            arrival_rate: 1.25,
            decay: 0.75,
            risk_aversion: 0.5,
            volatility: 0.4,
        };
        let quote = params.prepare().unwrap().quote(50.25, -3).unwrap();
        // 1 + γ/k = 5/3, 1 + k/γ = 5/2; use the paper's two distances from fair.
        let base = 2.0 * (5.0_f64 / 3.0).ln();
        let skew = (0.4 * 0.4 * 0.5 / (2.0 * 0.75 * 1.25) * (5.0_f64 / 3.0).powf(2.5)).sqrt();
        close(quote.bid, 50.25 - (base - 2.5 * skew));
        close(quote.ask, 50.25 + (base + 3.5 * skew));
    }

    #[test]
    fn zero_volatility_removes_inventory_skew() {
        let params = Glft {
            volatility: 0.0,
            ..BASE
        };
        let quote = params.prepare().unwrap().quote(100.0, 20).unwrap();
        close(quote.bid, 100.0 - LN_2);
        close(quote.ask, 100.0 + LN_2);
    }

    #[test]
    fn rejects_invalid_parameters() {
        let invalid = |arrival_rate, decay, risk_aversion, volatility| {
            Glft {
                arrival_rate,
                decay,
                risk_aversion,
                volatility,
            }
            .prepare()
            .is_err()
        };
        for x in INVALID_POSITIVE {
            assert!(invalid(x, 1.0, 1.0, 2.0), "arrival_rate={x}");
            assert!(invalid(2.0, x, 1.0, 2.0), "decay={x}");
            assert!(invalid(2.0, 1.0, x, 2.0), "risk_aversion={x}");
            if x != 0.0 {
                assert!(invalid(2.0, 1.0, 1.0, x), "volatility={x}");
            }
        }
    }

    #[test]
    fn validates_prices_before_and_after_inventory_skew() {
        let model = BASE.prepare().unwrap();
        for x in INVALID_POSITIVE {
            assert!(model.quote(x, -2).is_err(), "fair={x}");
        }
        assert!(model.quote(100.0, 50).is_err()); // skew pushes bid below zero
    }
}
