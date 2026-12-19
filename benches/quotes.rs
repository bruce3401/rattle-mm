mod support;

use rattle_mm::{
    guard::{Exposure, Lots, QuoteGuard},
    quoting::{Glft, Quoter},
    Book,
};
use std::hint::black_box;
use support::{measure, PASSES, SAMPLES, UPDATES};

fn main() {
    let inputs: Vec<_> = (0..UPDATES as i32)
        .map(|i| (100_000.0 + f64::from(i % 31) * 0.5, i % 41 - 20))
        .collect();
    let params = Glft {
        arrival_rate: 2.0,
        decay: 0.75,
        risk_aversion: 0.1,
        volatility: 2.0,
    };
    let fixed = Quoter::fixed(1.0).unwrap();
    let prepared = black_box(params).prepare().unwrap();
    // Wide enough for every test price to pass the opposite-touch check.
    let book = black_box(Book::new(99_980, 10, 100_040, 10).unwrap());
    let guard = black_box(QuoteGuard::new(1, 24).unwrap());
    let working = black_box(Lots { buy: 2, sell: 2 });
    let canceling = black_box(Lots { buy: 2, sell: 2 });
    let requested = black_box(Lots { buy: 5, sell: 5 });

    println!(
        "Rust quotes | {} | median ns/update over {SAMPLES} samples",
        std::env::consts::ARCH
    );
    println!("{PASSES} passes/sample x {UPDATES} (fair, inventory) pairs; warm buffers");
    println!(" batch      fixed    prepared GLFT    prepare+quote    prepared+guard");
    for n in [1, 8, 64, UPDATES] {
        let control = measure(&inputs, n, |(fair, q), _| fixed.quote(fair, q).unwrap());
        let hot = measure(&inputs, n, |(fair, q), _| prepared.quote(fair, q).unwrap());
        let full = measure(&inputs, n, |(fair, q), _| {
            // Same model, deliberately hide the parameters on every update.
            black_box(params).prepare().unwrap().quote(fair, q).unwrap()
        });
        let guarded = measure(&inputs, n, |(fair, position), _| {
            let raw = prepared.quote(fair, position).unwrap();
            let exposure = Exposure {
                position,
                working,
                canceling,
            };
            guard.apply(book, raw, exposure, requested).unwrap()
        });
        println!("{n:6} {control:10.3} {hot:16.3} {full:16.3} {guarded:17.3}");
    }
}
