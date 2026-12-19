mod support;

use rattle_mm::Book;
use support::{measure, PASSES, SAMPLES, UPDATES};

fn decoded(book: Book) -> (f64, u32, f64, f64) {
    let f = book.features();
    (f.mid(), f.spread, f.imbalance(), f.weighted_mid())
}

fn main() {
    let books: Vec<_> = (0..UPDATES as u32)
        .map(|i| {
            let bid = 100_000 + (i / 4) % 31;
            let ask = bid + 1 + (i / 7) % 3;
            Book::new(bid, 1 + i * 37 % 997, ask, 1 + i * 19 % 991).unwrap()
        })
        .collect();

    println!(
        "Rust L1 | {} | median ns/update over {SAMPLES} samples",
        std::env::consts::ARCH
    );
    println!("{PASSES} passes/sample x {UPDATES} prevalidated snapshots; warm buffers");
    println!(" batch      exact    decoded    decoded+OFI");
    for n in [1, 8, 64, UPDATES] {
        let exact = measure(&books, n, |book, _| book.features());
        let values = measure(&books, n, |book, _| decoded(book));
        let flow = measure(&books, n, |book, prev| {
            (decoded(book), book.ofi_since(prev))
        });
        println!("{n:6} {exact:10.3} {values:10.3} {flow:14.3}");
    }
}
