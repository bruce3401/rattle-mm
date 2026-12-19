use rattle_mm::{
    guard::{Exposure, GuardError, Lots, QuoteGuard},
    quoting::Quote,
    Book,
};

fn book(bid: u32, ask: u32) -> Book {
    Book::new(bid, 7, ask, 3).unwrap()
}

fn quote(bid: f64, ask: f64) -> Quote {
    Quote { bid, ask }
}

fn lots(buy: u32, sell: u32) -> Lots {
    Lots { buy, sell }
}

#[test]
fn rejects_invalid_configuration_and_either_off_grid_touch() {
    for (tick, limit) in [(0, 1), (1, -1), (1, i32::MIN)] {
        assert!(matches!(
            QuoteGuard::new(tick, limit),
            Err(GuardError::InvalidConfig)
        ));
    }
    let guard = QuoteGuard::new(5, 10).unwrap();
    for snapshot in [book(101, 120), book(100, 119)] {
        assert_eq!(
            guard.apply(
                snapshot,
                quote(105.0, 115.0),
                Exposure::default(),
                lots(1, 1)
            ),
            Err(GuardError::OffGridBook)
        );
    }
}

#[test]
fn rejects_bad_raw_prices_even_if_rounding_would_open_the_spread() {
    let guard = QuoteGuard::new(5, 10).unwrap();
    let apply = |raw| guard.apply(book(100, 120), raw, Exposure::default(), lots(1, 1));
    for x in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(apply(quote(x, 115.0)), Err(GuardError::InvalidQuote));
        assert_eq!(apply(quote(105.0, x)), Err(GuardError::InvalidQuote));
    }
    for bid in [107.0, 108.0] {
        assert_eq!(apply(quote(bid, 107.0)), Err(GuardError::InvalidQuote));
    }
}

#[test]
fn rounds_outward_and_reserves_both_working_and_canceling_lots() {
    let guard = QuoteGuard::new(5, 10).unwrap();
    let exposure = Exposure {
        position: 4,
        working: lots(2, 3),
        canceling: lots(1, 2),
    };
    let edge = 110.0_f64;
    for (raw, bid, ask) in [
        (quote(100.0, 120.0), 100, 120),
        (quote(edge.next_down(), edge.next_up()), 105, 115),
        (quote(99.75, 100.25), 95, 105),
        (quote(119.75, 120.25), 115, 125),
    ] {
        let q = guard
            .apply(book(100, 120), raw, exposure, lots(12, 12))
            .unwrap();
        assert_eq!(q.bid.map(|o| (o.price, o.lots)), Some((bid, 3)));
        assert_eq!(q.ask.map(|o| (o.price, o.lots)), Some((ask, 9)));
    }
}

#[test]
fn touching_or_crossing_either_side_rejects_the_pair() {
    let guard = QuoteGuard::new(5, 10).unwrap();
    for raw in [
        quote(120.0, 125.0),
        quote(125.0, 130.0),
        quote(95.0, 100.0),
        quote(90.0, 95.0),
    ] {
        assert_eq!(
            guard.apply(book(100, 120), raw, Exposure::default(), lots(1, 1)),
            Err(GuardError::WouldTake)
        );
    }
}

#[test]
fn checks_price_range_before_and_after_rounding() {
    let max = f64::from(u32::MAX);
    let apply = |tick, raw| {
        QuoteGuard::new(tick, 10).unwrap().apply(
            book(100, 120),
            raw,
            Exposure::default(),
            lots(1, 1),
        )
    };
    for ask in [max.next_down(), max] {
        let q = apply(5, quote(5.0, ask)).unwrap();
        assert_eq!(q.bid.unwrap().price, 5);
        assert_eq!(q.ask.unwrap().price, u32::MAX);
    }
    for (tick, raw) in [
        (10, quote(9.99, 120.0)),
        (10, quote(100.0, max - 0.25)), // rounds past u32::MAX
        (5, quote(100.0, max.next_up())),
        (1, quote(100.0, f64::MAX)),
    ] {
        assert_eq!(
            apply(tick, raw),
            Err(GuardError::PriceOutOfRange),
            "{raw:?}"
        );
    }
}

#[test]
fn extreme_positions_and_outstanding_lots_do_not_wrap() {
    let m = i32::MAX;
    let n = u32::MAX;
    let guard = QuoteGuard::new(1, m).unwrap();
    let apply = |position, working, canceling| {
        let e = Exposure {
            position,
            working,
            canceling,
        };
        guard.apply(book(100, 101), quote(100.0, 101.0), e, lots(n, n))
    };
    let none = Lots::default();
    let long = apply(m, none, none).unwrap();
    assert_eq!(long.bid, None);
    assert_eq!(long.ask.unwrap().lots, n - 1);
    let short = apply(-m, none, none).unwrap();
    assert_eq!(short.bid.unwrap().lots, n - 1);
    assert_eq!(short.ask, None);
    for result in [
        apply(i32::MIN, none, none),
        apply(-m, lots(n, 0), none),
        apply(m, none, lots(0, n)),
        apply(0, lots(n, n), lots(1, 1)),
    ] {
        assert_eq!(result, Err(GuardError::ExposureExceeded));
    }
}

fn partial(total: Lots) -> impl Iterator<Item = Lots> {
    (0..=total.buy).flat_map(move |b| (0..=total.sell).map(move |s| lots(b, s)))
}

// Each group can fill independently, including neither side or only one side.
fn safe(position: i32, limit: i32, groups: &[Lots]) -> bool {
    let Some((&group, rest)) = groups.split_first() else {
        return position.abs() <= limit;
    };
    partial(group).all(|f| safe(position + f.buy as i32 - f.sell as i32, limit, rest))
}

fn check_requests(limit: i32, e: Exposure) {
    let guard = QuoteGuard::new(5, limit).unwrap();
    for request in partial(lots(2, 2)) {
        let expected = partial(request)
            .filter(|&new| safe(e.position, limit, &[e.working, e.canceling, new]))
            .max_by_key(|l| l.buy + l.sell)
            .map(|l| ((l.buy > 0).then_some(l.buy), (l.sell > 0).then_some(l.sell)))
            .ok_or(GuardError::ExposureExceeded);
        let actual = guard
            .apply(book(100, 120), quote(105.0, 115.0), e, request)
            .map(|q| (q.bid.map(|o| o.lots), q.ask.map(|o| o.lots)));
        assert_eq!(actual, expected, "limit={limit} {e:?} {request:?}");
    }
}

#[test]
fn every_small_request_gets_the_largest_pair_safe_under_all_partial_fills() {
    for limit in 0..=2 {
        for position in -3..=3 {
            for working in partial(lots(2, 2)) {
                for canceling in partial(lots(2, 2)) {
                    check_requests(
                        limit,
                        Exposure {
                            position,
                            working,
                            canceling,
                        },
                    );
                }
            }
        }
    }
}
