//! The per-cell reduction of measured runs.

use std::time::Duration;

use super::median::{median_f64, median_of, median_u64};
use super::{RunSample, RunStats};

/// `samples` in the order they ran; `samples_ms` keeps that order.
pub(super) fn reduce(
    samples: &[RunSample],
    warmup_spent: Duration,
    timed_spent: Duration,
) -> RunStats {
    let mut walls: Vec<f64> = samples.iter().map(|s| s.wall_ms).collect();
    let samples_ms = walls.clone();
    let median_ms = median_f64(&mut walls);
    let n = walls.len() as f64;
    let mean = walls.iter().sum::<f64>() / n;
    let stddev_ms = if walls.len() > 1 {
        (walls.iter().map(|w| (w - mean) * (w - mean)).sum::<f64>() / (n - 1.0)).sqrt()
    } else {
        0.0
    };
    RunStats {
        median_ms,
        stddev_ms,
        min_ms: walls[0],
        samples_ms,
        max_rss_kb: samples.iter().map(|s| s.max_rss_kb).max().unwrap_or(0),
        user_ms: median_of(samples, |s| s.user_ms, median_f64),
        system_ms: median_of(samples, |s| s.system_ms, median_f64),
        instructions: median_of(samples, |s| s.instructions, median_u64),
        cycles: median_of(samples, |s| s.cycles, median_u64),
        pinstructions: median_of(samples, |s| s.pinstructions, median_u64),
        pcycles: median_of(samples, |s| s.pcycles, median_u64),
        phys_footprint_kb: samples.iter().filter_map(|s| s.phys_footprint_kb).max(),
        pageins: median_of(samples, |s| s.pageins, median_u64),
        diskio_read_bytes: median_of(samples, |s| s.diskio_read_bytes, median_u64),
        diskio_written_bytes: median_of(samples, |s| s.diskio_written_bytes, median_u64),
        minor_faults: median_of(samples, |s| s.minor_faults, median_u64),
        major_faults: median_of(samples, |s| s.major_faults, median_u64),
        ctx_switches: median_of(samples, |s| s.ctx_switches, median_u64),
        warmup_spent,
        timed_spent,
    }
}
