//! Read chronological `bid bid_size ask ask_size` rows for one instrument.
use rattle_mm::Book;
use std::io;

fn parse(line: &str) -> Result<Book, String> {
    let mut fields = line.split_whitespace();
    let mut row = [0; 4];
    for field in &mut row {
        *field = fields
            .next()
            .ok_or("missing field")?
            .parse()
            .map_err(|_| "expected unsigned ticks and lots")?;
    }
    if fields.next().is_some() {
        return Err("extra field".into());
    }
    let [bid, bid_size, ask, ask_size] = row;
    Book::new(bid, bid_size, ask, ask_size).map_err(|e| format!("invalid book: {e:?}"))
}

fn main() -> Result<(), String> {
    let mut previous = None;
    println!("mid_ticks spread_ticks imbalance weighted_mid_ticks ofi_lots");
    for (i, line) in io::stdin().lines().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        let book = parse(&line).map_err(|e| format!("line {}: {e}", i + 1))?;
        let f = book.features();
        let ofi = previous.map_or_else(|| "-".to_owned(), |prev| book.ofi_since(prev).to_string());
        println!(
            "{} {} {} {} {ofi}",
            f.mid(),
            f.spread,
            f.imbalance(),
            f.weighted_mid()
        );
        previous = Some(book);
    }
    Ok(())
}
