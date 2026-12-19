//! Compare possible outcomes of canceling one buy lot. These are independent
//! snapshots: none of the proposed replacement orders is actually submitted.
use rattle_mm::{
    guard::{Exposure, GuardError, Lots, QuoteGuard},
    quoting::Quoter,
    Book,
};

fn main() -> Result<(), GuardError> {
    let book = Book::new(99, 8, 101, 7).unwrap();
    let model = Quoter::fixed(0.25).unwrap();
    let guard = QuoteGuard::new(1, 10)?;
    let request = Lots { buy: 5, sell: 5 };

    println!("scenario        position  working  canceling  new_buy  new_sell");
    for (scenario, position, working, canceling) in [
        ("before cancel", 6, 3, 0),
        ("cancel pending", 6, 2, 1),
        ("canceled", 6, 2, 0),
        ("filled first", 7, 2, 0),
        ("at limit", 10, 0, 0),
    ] {
        let exposure = Exposure {
            position,
            working: Lots {
                buy: working,
                sell: 0,
            },
            canceling: Lots {
                buy: canceling,
                sell: 0,
            },
        };
        let raw = model.quote(book.features().mid(), position).unwrap();
        let out = guard.apply(book, raw, exposure, request)?;
        let buy = out.bid.map_or(0, |order| order.lots);
        let sell = out.ask.map_or(0, |order| order.lots);
        println!("{scenario:<14}  {position:8}  {working:7}  {canceling:9}  {buy:7}  {sell:8}");
    }
    Ok(())
}
