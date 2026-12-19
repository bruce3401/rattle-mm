//! Report event-weighted, maker-side markouts from a single merged spot tape.
mod common;

use rattle_mm::markout::{Observation, Side, HORIZONS_US};
use std::io;

#[derive(Default)]
struct Stats {
    count: u64,
    sum_x2: [i128; 3],
    adverse: [u64; 3],
}

impl Stats {
    fn add(&mut self, event: &Observation) {
        self.count += 1;
        for (i, x) in event.markout_x2.iter().copied().enumerate() {
            self.sum_x2[i] += i128::from(x);
            self.adverse[i] += u64::from(x < 0);
        }
    }

    fn report(&self, side: Side, signal: &str, pressure: &str) {
        if self.count == 0 {
            return;
        }
        print!("{side:?},{signal},{pressure},{}", self.count);
        let n = self.count as f64;
        for (sum, negative) in self.sum_x2.iter().zip(self.adverse) {
            print!(
                ",{:.4},{:.2}",
                *sum as f64 / (2.0 * n),
                100.0 * negative as f64 / n
            );
        }
        println!();
    }
}

fn main() -> Result<(), String> {
    let tape = common::read_tape(io::stdin().lock())?.tape;

    // Each print contributes to one bin per signal. Zero pressure is separate.
    let mut totals: [Stats; 2] = Default::default();
    let mut bins: [[[Stats; 3]; 3]; 2] = Default::default();
    for event in tape.observations() {
        let side = usize::from(event.maker == Side::Sell);
        totals[side].add(&event);
        let direction = if side == 0 { 1 } else { -1 };
        let signals = [
            i128::from(event.imbalance > 0.0) - i128::from(event.imbalance < 0.0),
            event.ofi_lots.signum(),
            event.trade_flow_lots.signum(),
        ];
        for (i, sign) in signals.into_iter().enumerate() {
            let bin = (1 + direction * sign) as usize;
            bins[side][i][bin].add(&event);
        }
    }
    let kept = totals[0].count + totals[1].count;
    eprintln!("trades={} eligible={kept}", tape.trade_count());
    if kept == 0 {
        return Err("no trades with a complete, continuous book window".into());
    }
    print!("maker,signal,pressure,n");
    for us in HORIZONS_US {
        let ms = us / 1_000;
        print!(",mean_ticks_{ms}ms,negative_pct_{ms}ms");
    }
    println!();
    for (i, side) in [Side::Buy, Side::Sell].into_iter().enumerate() {
        totals[i].report(side, "all", "all");
        for (signal, groups) in ["obi", "ofi", "trade_flow"].into_iter().zip(&bins[i]) {
            for (pressure, stats) in ["against", "neutral", "with"].into_iter().zip(groups) {
                stats.report(side, signal, pressure);
            }
        }
    }
    Ok(())
}
