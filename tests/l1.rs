use rattle_mm::{Book, BookError};

#[test]
fn rejects_zero_prices_locked_or_crossed_quotes_and_empty_sides() {
    assert_eq!(Book::new(0, 1, 2, 1), Err(BookError::ZeroPrice));
    assert_eq!(Book::new(1, 1, 0, 1), Err(BookError::ZeroPrice));
    assert_eq!(Book::new(2, 1, 2, 1), Err(BookError::NotOpen));
    assert_eq!(Book::new(3, 1, 2, 1), Err(BookError::NotOpen));
    assert_eq!(Book::new(1, 0, 2, 1), Err(BookError::EmptySide));
    assert_eq!(Book::new(1, 1, 2, 0), Err(BookError::EmptySide));
}

#[test]
fn larger_bid_size_pulls_weighted_mid_toward_ask() {
    let f = Book::new(100, 6, 103, 2).unwrap().features();
    assert_eq!((f.mid_x2, f.spread, f.depth), (203, 3, 8));
    assert_eq!((f.imbalance_num, f.weighted_offset_num), (4, 18));
    assert_eq!(f.mid(), 101.5);
    assert_eq!(f.imbalance(), 0.5);
    assert_eq!(f.weighted_mid(), 102.25);
}

fn check_features(bid: u32, bid_size: u32, ask: u32, ask_size: u32) {
    let book = Book::new(bid, bid_size, ask, ask_size).unwrap();
    let f = book.features();
    let [b, qb, a, qa] = [bid, bid_size, ask, ask_size].map(u128::from);
    let depth = qb + qa;
    let imbalance = i128::from(bid_size) - i128::from(ask_size);
    // Direct price-size products can sum to more than u64::MAX.
    let weighted = b * qa + a * qb;
    let reconstructed = b * u128::from(f.depth) + u128::from(f.weighted_offset_num);
    assert_eq!(reconstructed, weighted, "{book:?}");
    assert_eq!(u128::from(f.mid_x2), b + a, "{book:?}");
    assert_eq!(b + u128::from(f.spread), a, "{book:?}");
    assert_eq!(u128::from(f.depth), depth, "{book:?}");
    assert_eq!(i128::from(f.imbalance_num), imbalance, "{book:?}");
    assert_eq!(f.mid(), (b + a) as f64 / 2.0, "{book:?}");
    assert_eq!(f.imbalance(), imbalance as f64 / depth as f64, "{book:?}");
    let expected = weighted as f64 / depth as f64;
    let tolerance = 2.0 * f64::EPSILON * expected;
    assert!((f.weighted_mid() - expected).abs() <= tolerance, "{book:?}");
}

#[test]
fn every_small_open_book_matches_direct_rationals() {
    for ask in 2..=8 {
        for bid in 1..ask {
            for bid_size in 1..=8 {
                for ask_size in 1..=8 {
                    check_features(bid, bid_size, ask, ask_size);
                }
            }
        }
    }
}

#[test]
fn extreme_prices_and_sizes_preserve_full_width() {
    let m = u32::MAX;
    check_features(m - 1, m, m, m);
    check_features(1, m, m, m);
    check_features(1, m, m, 1);
    check_features(1, 1, m, m);

    let low = Book::new(1, 1, 2, m).unwrap();
    let high = Book::new(m - 1, m, m, 1).unwrap();
    assert_eq!(high.ofi_since(low), 2 * i64::from(m));
    assert_eq!(low.ofi_since(high), -2 * i64::from(m));
}

#[test]
fn ofi_counts_size_changes_and_price_moves_in_both_directions() {
    let previous = Book::new(100, 7, 105, 11).unwrap();
    for (bid, bid_size, ask, ask_size, expected) in [
        (100, 7, 105, 11, 0),
        (100, 3, 105, 11, -4),
        (100, 7, 105, 5, 6),
        (101, 13, 105, 11, 13),
        (99, 13, 105, 11, -7),
        (100, 7, 104, 17, -17),
        (100, 7, 106, 17, 11),
        (101, 13, 104, 17, -4),
    ] {
        let current = Book::new(bid, bid_size, ask, ask_size).unwrap();
        assert_eq!(current.ofi_since(previous), expected, "{current:?}");
        assert_eq!(previous.ofi_since(current), -expected, "{current:?}");
    }
}
