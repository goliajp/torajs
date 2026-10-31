//! The measurement loop, Welch's t-test and the shared helpers.

use std::hint::black_box;
use std::time::Instant;

use torajs_crypto::cpu::{CpuFeatures, Feature};

/// Calls per measurement, so one sample spans many timer ticks.
const BATCH: usize = 8;
/// Inputs generated ahead of each stretch of measurements.
const CHUNK: usize = 1 << 16;

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub fn fill(&mut self, b: &mut [u8]) {
        for x in b {
            *x = self.next() as u8;
        }
    }
}

#[derive(Default)]
struct Moments {
    n: f64,
    mean: f64,
    m2: f64,
}

impl Moments {
    fn push(&mut self, x: f64) {
        self.n += 1.0;
        let d = x - self.mean;
        self.mean += d / self.n;
        self.m2 += d * (x - self.mean);
    }

    fn var(&self) -> f64 {
        self.m2 / (self.n - 1.0)
    }
}

fn welch(a: &Moments, b: &Moments) -> f64 {
    (a.mean - b.mean) / (a.var() / a.n + b.var() / b.n).sqrt()
}

/// Times `op` on `samples` inputs of `L` bytes from
/// `input(class, rng, buf)` and returns the largest |t| over the uncropped
/// samples and samples cropped at the 50th, 75th and 90th percentile
/// (dudect crops to drop interrupts and other long-tail noise).
pub fn run<const L: usize>(
    name: &str,
    mut input: impl FnMut(usize, &mut Rng, &mut [u8; L]),
    mut op: impl FnMut(&mut [u8; L]),
) -> f64 {
    let samples: usize = std::env::var("DUDECT_SAMPLES")
        .ok()
        .map(|s| s.parse().expect("DUDECT_SAMPLES"))
        .unwrap_or(1_000_000);
    let mut rng = Rng(0x2545_f491_4f6c_dd1d ^ name.len() as u64);
    let mut classes = Vec::with_capacity(samples);
    let mut times = Vec::with_capacity(samples);
    // inputs are made a chunk at a time, apart from the timed calls: making
    // one right before its measurement would put class-dependent work
    // (random generation or a plain copy) next to the timer
    let mut inputs = Vec::with_capacity(CHUNK);
    while classes.len() < samples {
        inputs.clear();
        for _ in 0..CHUNK.min(samples - classes.len()) {
            let class = (rng.next() & 1) as usize;
            let mut x = [0u8; L];
            input(class, &mut rng, &mut x);
            classes.push(class);
            inputs.push(x);
        }
        for x in &inputs {
            // each call gets its own copy, made before the timer starts:
            // the copy itself (fetching the input, storing it) runs faster
            // on some byte patterns and is not part of the operation under
            // test
            let mut bufs = black_box([*x; BATCH]);
            let start = Instant::now();
            for b in &mut bufs {
                op(black_box(b));
            }
            times.push(start.elapsed().as_nanos() as f64);
        }
    }
    let mut sorted = times.clone();
    sorted.sort_by(f64::total_cmp);
    let mut worst = 0.0f64;
    for pct in [100, 90, 75, 50] {
        let cut = sorted[(samples - 1) * pct / 100];
        let mut m = [Moments::default(), Moments::default()];
        for (&t, &c) in times.iter().zip(&classes) {
            if t <= cut {
                m[c].push(t);
            }
        }
        let t = welch(&m[0], &m[1]);
        println!(
            "{name}: crop p{pct} n={}/{} mean {:.1}/{:.1} ns t={t:.2}",
            m[0].n, m[1].n, m[0].mean, m[1].mean
        );
        worst = worst.max(t.abs());
    }
    worst
}

/// The portable code paths, with data-independent timing switched on where
/// the build target guarantees the feature: a CPU that has the mode makes
/// no timing promise with it off. On an Apple M4 Pro, ChaCha20-Poly1305
/// sealing 1 KiB of zeros on the portable code measured |t| 12 to 15 with
/// the mode off and 2.2 with it on, the machine code being the same.
pub fn portable() -> CpuFeatures {
    let target = CpuFeatures::compile_time();
    let mut cpu = CpuFeatures::portable();
    for f in [Feature::Aarch64Dit, Feature::Aarch64Sb] {
        if target.has(f) {
            // SAFETY: the build target enables the feature, so every CPU
            // the binary runs on has it.
            cpu = unsafe { cpu.with(f) };
        }
    }
    cpu
}

pub fn assert_ct(t: f64) {
    println!("max |t| {t:.2}");
    assert!(t < 10.0, "|t| = {t:.2}");
}
