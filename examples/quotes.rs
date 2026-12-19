use rattle_mm::quoting::{Glft, QuoteError, Quoter};
use rattle_mm::Book;

fn main() -> Result<(), QuoteError> {
    let fair = Book::new(99, 5, 101, 5).unwrap().features().mid();
    let fixed = Quoter::fixed(1.0)?;
    let glft = Glft {
        arrival_rate: 2.0,
        decay: 1.0,
        risk_aversion: 1.0,
        volatility: 2.0,
    }
    .prepare()?;

    println!("inventory  fixed bid/ask      GLFT bid/ask (raw ticks)");
    for q in [-2, 0, 2] {
        let control = fixed.quote(fair, q)?;
        let model = glft.quote(fair, q)?;
        println!(
            "{q:>9}  {:>6.2} / {:>6.2}    {:>8.4} / {:>8.4}",
            control.bid, control.ask, model.bid, model.ask
        );
    }
    Ok(())
}
