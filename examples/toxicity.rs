//! Chronological experiment: two training days, one validation day, then test days.
mod common;

use common::{read_tape, Recording};
use rattle_mm::{
    markout::{Observation, Side},
    toxicity::{Predictors, Pressure, ToxicityModel},
};
use std::{env, fs::File, io::BufReader};

const DAY_US: u64 = 86_400_000_000;

fn load() -> Result<Vec<Recording>, String> {
    let mut days = Vec::new();
    let mut previous = None;
    for path in env::args().skip(1) {
        let file = File::open(&path).map_err(|e| format!("{path}: {e}"))?;
        let day = read_tape(BufReader::new(file)).map_err(|e| format!("{path}: {e}"))?;
        let date = day.first_us / DAY_US;
        if day.last_us / DAY_US != date || previous.is_some_and(|p| p >= date) {
            return Err(format!(
                "{path}: provide distinct UTC days in chronological order"
            ));
        }
        previous = Some(date);
        eprintln!("day={} prints={}", days.len() + 1, day.tape.trade_count());
        days.push(day);
    }
    if days.len() < 4 {
        return Err("usage: toxicity TRAIN1 TRAIN2 VALIDATION TEST [TEST ...]".into());
    }
    Ok(days)
}

#[derive(Default)]
struct Band {
    count: usize,
    adverse: usize,
    sum_x2: i128,
}

impl Band {
    fn write(&self) {
        print!(",{}", self.count);
        if self.count == 0 {
            print!(",,");
        } else {
            let n = self.count as f64;
            print!(
                ",{:.5},{:.3}",
                self.adverse as f64 / n,
                self.sum_x2 as f64 / (2.0 * n)
            );
        }
    }
}

fn evaluate(rows: &[Observation], obi: ToxicityModel, full: ToxicityModel) -> Result<(), String> {
    let mut errors = [0.0; 3];
    let mut bands = [Band::default(), Band::default()];
    for row in rows.iter().filter(|r| r.maker == full.maker()) {
        let pressure = Pressure::from(row);
        let mark = row.markout_x2[1];
        let y = usize::from(mark < 0);
        let score = |model: ToxicityModel| model.predict(pressure).map_err(|e| format!("{e:?}"));
        let p = score(full)?;
        for (sum, prediction) in errors.iter_mut().zip([full.base_rate(), score(obi)?, p]) {
            *sum += (prediction - y as f64).powi(2);
        }
        let band = &mut bands[usize::from(p >= 0.5)];
        band.count += 1;
        band.adverse += y;
        band.sum_x2 += i128::from(mark);
    }
    let n = bands[0].count + bands[1].count;
    if n == 0 {
        return Err(format!("no eligible {:?} observations", full.maker()));
    }
    print!(",{n}");
    for sum in errors {
        print!(",{:.6}", sum / n as f64);
    }
    for band in bands {
        band.write();
    }
    println!();
    Ok(())
}

fn main() -> Result<(), String> {
    let days = load()?;
    println!("day,split,sampling,lag_ms,maker,train_n,n,brier_constant,brier_obi,brier_full,low_n,low_negative,low_mean_ticks,high_n,high_negative,high_mean_ticks");
    for (sampling, gap) in [("burst", Some(1_000)), ("print", None)] {
        for lag_ms in [1, 10, 50] {
            let observations = |day: &Recording| {
                day.tape
                    .observations_with(lag_ms * 1_000, gap)
                    .collect::<Vec<_>>()
            };
            let mut train = observations(&days[0]);
            train.extend(observations(&days[1]));
            let mut models = Vec::new();
            for side in [Side::Buy, Side::Sell] {
                let fit = |predictors| {
                    ToxicityModel::fit(&train, side, predictors)
                        .map_err(|e| format!("{side:?} training failed: {e:?}"))
                };
                let count = train.iter().filter(|r| r.maker == side).count();
                models.push((
                    count,
                    fit(Predictors::Imbalance)?,
                    fit(Predictors::ImbalanceAndFlow)?,
                ));
            }
            for (index, day) in days.iter().enumerate().skip(2) {
                let split = if index == 2 { "validation" } else { "test" };
                let rows = observations(day);
                for &(count, obi, full) in &models {
                    print!(
                        "{},{split},{sampling},{lag_ms},{:?},{count}",
                        index + 1,
                        full.maker()
                    );
                    evaluate(&rows, obi, full)?;
                }
            }
        }
    }
    Ok(())
}
