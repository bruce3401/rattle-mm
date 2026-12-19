use rattle_mm::{Book, BookError};

// SAFETY: The spread.h ABI takes two integers by value and defines a result
// for every pair, including zero for a locked or crossed quote.
unsafe extern "C" {
    safe fn rattle_spread(bid: u64, ask: u64) -> u64;
}

fn main() {
    let open = [
        (1, 2),
        (20, 25),
        (10_000, 10_007),
        (123, 65_660),
        (0x7fff_ffff, 0x8000_0001),
        (u32::MAX - 1, u32::MAX),
        (1, u32::MAX),
    ];
    for (bid, ask) in open {
        let expected = Book::new(bid, 1, ask, 1).unwrap().features().spread;
        let actual = rattle_spread(bid.into(), ask.into());
        assert_eq!(actual, u64::from(expected), "bid={bid}, ask={ask}");
    }
    for (bid, ask) in [(20, 20), (u32::MAX, 1)] {
        assert_eq!(Book::new(bid, 1, ask, 1), Err(BookError::NotOpen));
        let actual = rattle_spread(bid.into(), ask.into());
        assert_eq!(actual, 0, "bid={bid}, ask={ask}");
    }
    println!(
        "Rattle ARM64: spread matched Rust for {} open quotes; locked and crossed returned zero",
        open.len()
    );
}
