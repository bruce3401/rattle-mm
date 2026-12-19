#![cfg(feature = "std")]

use rattle_mm::{
    markout::{Side, Tape},
    Book,
};

fn book(bid: u32, bid_size: u32, ask_size: u32) -> Book {
    Book::new(bid, bid_size, bid + 1, ask_size).unwrap()
}

#[test]
fn features_use_only_the_half_open_window_before_decision() {
    let mut tape = Tape::default();
    // For the trade at 201_000 the window is [100_000, 200_000).
    tape.push_book(99_998, book(100, 7, 1)).unwrap();
    tape.push_book(99_999, book(100, 4, 4)).unwrap();
    tape.push_trade(99_999, Side::Sell, 100, 30).unwrap();
    tape.push_book(100_000, book(100, 6, 4)).unwrap();
    tape.push_trade(100_000, Side::Buy, 101, 9).unwrap();
    tape.push_book(199_999, book(101, 6, 2)).unwrap();
    tape.push_trade(199_999, Side::Sell, 101, 4).unwrap();
    tape.push_book(200_000, book(102, 1, 9)).unwrap();
    tape.push_trade(200_000, Side::Buy, 103, 20).unwrap();
    tape.push_trade(201_000, Side::Sell, 102, 1).unwrap();
    for us in [501_000, 901_000, 1_201_000] {
        tape.push_book(us, book(103, 2, 7)).unwrap();
    }

    let row = tape.observations().find(|o| o.trade_us == 201_000).unwrap();
    assert_eq!(row.imbalance, 0.5);
    assert_eq!(row.ofi_lots, 12); // Bid grows by 2, then both prices rise: +6 +4.
    assert_eq!(row.trade_flow_lots, 5);

    // Moving the cutoff back 1us includes 99_999 and excludes 199_999.
    let earlier = tape.observations_with(1_001, None).last().unwrap();
    assert_eq!(earlier.trade_us, row.trade_us);
    assert_eq!(earlier.imbalance, 0.2);
    assert_eq!(earlier.ofi_lots, -4);
    assert_eq!(earlier.trade_flow_lots, -21);
}

#[test]
fn maker_marks_use_trade_price_and_last_book_at_or_before_each_horizon() {
    let mut tape = Tape::default();
    let t = 201_000;
    tape.push_book(99_999, book(100, 4, 4)).unwrap();
    tape.push_trade(t, Side::Sell, 105, 1).unwrap();
    tape.push_trade(t, Side::Buy, 105, 1).unwrap();
    for (offset, bid) in [
        (10_000, 104),
        (10_000, 106),
        (99_999, 102),
        (100_001, 110),
        (400_000, 111),
        (700_000, 112),
        (1_000_000, 105),
        (1_000_001, 113),
    ] {
        tape.push_book(t + offset, book(bid, 1, 1)).unwrap();
    }

    // Midpoints are 106.5, 102.5, 105.5; both trades are away from the touch.
    let mut rows = tape.observations().map(|o| (o.maker, o.markout_x2));
    assert_eq!(rows.next(), Some((Side::Buy, [3, -5, 1])));
    assert_eq!(rows.next(), Some((Side::Sell, [-3, 5, -1])));
    assert_eq!(rows.next(), None);

    // The signal window moves, but its inputs are constant on this tape.
    assert!(tape.observations().eq(tape.observations_with(0, None)));
}

#[test]
fn bursts_keep_first_prices_and_all_historical_flow() {
    let mut tape = Tape::default();
    let t = 201_000;
    tape.push_book(0, book(100, 1, 1)).unwrap();
    tape.push_book(t, book(101, 7, 1)).unwrap();
    tape.push_trade(t, Side::Buy, 102, 2).unwrap();
    tape.push_trade(t, Side::Buy, 110, 3).unwrap();
    tape.push_trade(t, Side::Sell, 100, 7).unwrap();
    tape.push_trade(t + 10, Side::Sell, 99, 11).unwrap();
    tape.push_trade(t + 20, Side::Sell, 95, 13).unwrap();
    tape.push_trade(t + 31, Side::Sell, 99, 17).unwrap();
    for us in [t + 300_000, t + 700_000, t + 1_000_031] {
        tape.push_book(us, book(101, 7, 1)).unwrap();
    }

    assert_eq!(tape.observations().count(), 6);
    assert!(tape.observations().eq(tape.observations_with(1_000, None)));
    assert_eq!(tape.observations_with(0, Some(0)).count(), 5);
    let rows: Vec<_> = tape.observations_with(0, Some(10)).collect();
    assert_eq!(rows.len(), 3);
    for row in &rows[..2] {
        assert_eq!(row.trade_us, t);
        assert_eq!(row.imbalance, 0.0); // Even with zero lag, exclude the tied book.
        assert_eq!(row.ofi_lots, 0);
        assert_eq!(row.trade_flow_lots, 0);
    }
    assert_eq!(rows[0].markout_x2, [1; 3]);
    assert_eq!(rows[1].markout_x2, [3; 3]);
    assert_eq!(rows[2].trade_us, t + 31);
    assert_eq!(rows[2].trade_flow_lots, 2 + 3 - 7 - 11 - 13);
}

#[test]
fn ineligible_burst_leader_still_suppresses_the_next_print() {
    let mut tape = Tape::default();
    let b = book(100, 1, 1);
    tape.push_book(0, b).unwrap();
    tape.push_book(500_001, b).unwrap(); // First book after a gap.
    tape.push_trade(601_001, Side::Buy, 101, 1).unwrap();
    tape.push_trade(601_002, Side::Buy, 101, 1).unwrap();
    for us in [901_000, 1_301_000, 1_601_002] {
        tape.push_book(us, b).unwrap();
    }

    // At 1ms lag only the second window has a seed after the gap.
    let trades: Vec<_> = tape.observations().map(|o| o.trade_us).collect();
    assert_eq!(trades, [601_002]);
    assert_eq!(tape.observations_with(1_000, Some(1)).count(), 0);
    assert_eq!(tape.observations_with(1_001, None).count(), 0);
    assert_eq!(tape.observations_with(0, None).count(), 2);
    assert_eq!(tape.observations_with(u64::MAX, None).count(), 0);
}

#[test]
fn requires_strict_seed_and_continuous_books_through_one_second() {
    let t = u64::MAX - 1_000_000;
    for (seed_age, gap, tail, expected) in [
        (101_001, 500_000, 1_000_000, Some(t)),
        (101_000, 500_000, 1_000_000, None),
        (101_001, 500_001, 1_000_000, None),
        (101_001, 500_000, 999_999, None),
    ] {
        let mut tape = Tape::default();
        let b = book(100, 1, 1);
        tape.push_book(t - seed_age, b).unwrap();
        tape.push_book(t, b).unwrap();
        tape.push_trade(t, Side::Buy, 101, 1).unwrap();
        tape.push_trade(t + 1, Side::Buy, 101, 1).unwrap(); // Horizon overflows.
        tape.push_book(t + gap, b).unwrap();
        tape.push_book(t + tail, b).unwrap();
        let mut trades = tape.observations().map(|o| o.trade_us);
        assert_eq!(trades.next(), expected, "{seed_age} {gap} {tail}");
        assert_eq!(trades.next(), None);
    }
}

#[test]
fn rejects_zero_trade_fields_and_time_reversals_across_event_types() {
    let mut tape = Tape::default();
    let b = book(100, 1, 1);
    tape.push_book(10, b).unwrap();
    assert!(tape.push_trade(9, Side::Buy, 101, 1).is_err());
    assert!(tape.push_trade(10, Side::Buy, 0, 1).is_err());
    assert!(tape.push_trade(10, Side::Buy, 101, 0).is_err());
    tape.push_trade(11, Side::Sell, 100, 1).unwrap();
    assert!(tape.push_book(10, b).is_err());
    tape.push_book(11, b).unwrap();
}
