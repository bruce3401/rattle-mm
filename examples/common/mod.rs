use rattle_mm::{
    markout::{Side, Tape},
    Book,
};
use std::io::BufRead;

pub struct Recording {
    pub tape: Tape,
    pub first_us: u64,
    pub last_us: u64,
}

pub fn read_tape(reader: impl BufRead) -> Result<Recording, String> {
    let mut recording = Recording {
        tape: Tape::default(),
        first_us: u64::MAX,
        last_us: 0,
    };
    for (index, line) in reader.lines().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        let us =
            append(&mut recording.tape, &line).map_err(|e| format!("row {}: {e}", index + 1))?;
        recording.first_us = recording.first_us.min(us);
        recording.last_us = us;
    }
    if recording.first_us > recording.last_us {
        return Err("empty recording".into());
    }
    Ok(recording)
}

fn append(tape: &mut Tape, line: &str) -> Result<u64, &'static str> {
    let mut fields = line.split_whitespace();
    let kind = fields.next().ok_or("empty row")?;
    let us = fields
        .next()
        .ok_or("missing time")?
        .parse()
        .map_err(|_| "bad time")?;
    let number = |field: Option<&str>| {
        field
            .ok_or("missing field")?
            .parse::<u32>()
            .map_err(|_| "bad ticks or lots")
    };
    let result = match kind {
        "B" => {
            let book = Book::new(
                number(fields.next())?,
                number(fields.next())?,
                number(fields.next())?,
                number(fields.next())?,
            )
            .map_err(|_| "invalid book")?;
            tape.push_book(us, book)
        }
        "T" => {
            let aggressor = match fields.next() {
                Some("buy") => Side::Buy,
                Some("sell") => Side::Sell,
                _ => return Err("expected buy or sell aggressor"),
            };
            tape.push_trade(
                us,
                aggressor,
                number(fields.next())?,
                number(fields.next())?,
            )
        }
        _ => return Err("expected B or T"),
    };
    if fields.next().is_some() {
        return Err("extra field");
    }
    result.map_err(|_| "out-of-order timestamp or invalid trade")?;
    Ok(us)
}
