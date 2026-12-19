//! Timing samples are whole passes, not timestamps on individual updates.
use std::{hint::black_box, time::Instant};

pub const UPDATES: usize = 8192;
pub const PASSES: usize = 64;
pub const SAMPLES: usize = 21;

pub fn measure<I: Copy, T: Copy>(inputs: &[I], batch: usize, kernel: impl Fn(I, I) -> T) -> f64 {
    assert_eq!(inputs.len() % batch, 0);
    let mut output = vec![kernel(inputs[0], inputs[0]); batch];
    let mut pass = || {
        let mut previous = inputs[inputs.len() - 1];
        for chunk in inputs.chunks_exact(batch) {
            for (slot, &current) in output.iter_mut().zip(black_box(chunk)) {
                *slot = kernel(current, previous);
                previous = current;
            }
            black_box(&output[..]);
        }
    };
    for _ in 0..PASSES {
        pass();
    }
    let mut elapsed = [0; SAMPLES];
    for ns in &mut elapsed {
        let start = Instant::now();
        for _ in 0..PASSES {
            pass();
        }
        *ns = start.elapsed().as_nanos();
    }
    elapsed.sort_unstable();
    elapsed[SAMPLES / 2] as f64 / (PASSES * inputs.len()) as f64
}
