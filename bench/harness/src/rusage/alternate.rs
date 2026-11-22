//! Two programs timed in turn within one cell.
//!
//! Two arms measured minutes apart can read a difference neither binary
//! has: the processes of a later segment were seen to get fewer cycles
//! per CPU millisecond than those of the segment just before. Taking
//! turns run by run puts both arms in the same stretch of time. The
//! unmeasured runs alternate a b a b; the measured ones go in ABBA
//! blocks, so neither arm always runs second, and the arm that starts
//! is the caller's to flip between cells.

use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::{RunStats, reduce, run_once};

/// The arm (0 = a, 1 = b) of each of the `2 * runs` measured runs.
pub(crate) fn abba_order(runs: u32, start: usize) -> Vec<usize> {
    (0..2 * runs as usize)
        .map(|k| start ^ (k.div_ceil(2) & 1))
        .collect()
}

/// The arm of each of the `2 * warmup` unmeasured runs.
fn warmup_order(warmup: u32, start: usize) -> Vec<usize> {
    (0..2 * warmup as usize).map(|k| start ^ (k & 1)).collect()
}

/// `warmup` unmeasured runs and `runs` measured ones of each arm, in
/// turn, `start` (0 or 1) first. A failure in either arm fails both:
/// no arm's samples are returned without the other's.
pub(crate) fn measure_runs_alternating(
    argv: [&[String]; 2],
    warmup: u32,
    runs: u32,
    start: usize,
    env: &[(String, String)],
    timeout: Duration,
) -> Result<[RunStats; 2]> {
    anyhow::ensure!(argv.iter().all(|a| !a.is_empty()), "empty command");
    anyhow::ensure!(runs >= 1, "runs must be at least 1");
    anyhow::ensure!(start < 2, "start arm must be 0 or 1");
    let name = |arm: usize| if arm == 0 { "a" } else { "b" };
    let t = Instant::now();
    for arm in warmup_order(warmup, start) {
        run_once(argv[arm], env, timeout).with_context(|| format!("arm {}", name(arm)))?;
    }
    let warmup_spent = t.elapsed();
    let t = Instant::now();
    let mut samples = [
        Vec::with_capacity(runs as usize),
        Vec::with_capacity(runs as usize),
    ];
    for arm in abba_order(runs, start) {
        let s = run_once(argv[arm], env, timeout).with_context(|| format!("arm {}", name(arm)))?;
        samples[arm].push(s);
    }
    // each arm is charged half of the shared wall time
    let (warmup_spent, timed_spent) = (warmup_spent / 2, t.elapsed() / 2);
    Ok([
        reduce(&samples[0], warmup_spent, timed_spent),
        reduce(&samples[1], warmup_spent, timed_spent),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abba_gives_both_arms_the_same_count() {
        for runs in [1, 5, 6, 15] {
            for start in [0, 1] {
                let o = abba_order(runs, start);
                assert_eq!(o.len(), 2 * runs as usize);
                let b = o.iter().filter(|&&a| a == 1).count();
                assert_eq!(b, runs as usize, "runs={runs} start={start}: {o:?}");
            }
        }
        assert_eq!(abba_order(5, 0), [0, 1, 1, 0, 0, 1, 1, 0, 0, 1]);
    }

    #[test]
    fn flipping_the_start_mirrors_the_order() {
        for runs in [5, 15] {
            let a = abba_order(runs, 0);
            let b = abba_order(runs, 1);
            assert!(a.iter().zip(&b).all(|(x, y)| x ^ y == 1), "{a:?} {b:?}");
        }
        assert_eq!(warmup_order(2, 0), [0, 1, 0, 1]);
        assert_eq!(warmup_order(2, 1), [1, 0, 1, 0]);
    }

    fn argv(s: &str) -> Vec<String> {
        crate::runner::split_cmd(s)
    }

    #[test]
    fn two_programs_give_one_sample_set_each() {
        let (a, b) = (argv("/usr/bin/true"), argv("/bin/sh -c :"));
        let [sa, sb] =
            measure_runs_alternating([&a, &b], 2, 5, 1, &[], Duration::from_secs(5)).unwrap();
        assert_eq!((sa.samples_ms.len(), sb.samples_ms.len()), (5, 5));
        assert!(sa.median_ms > 0.0 && sb.median_ms > 0.0);
    }

    #[test]
    fn one_failing_arm_fails_the_cell() {
        let (ok, bad) = (argv("/usr/bin/true"), argv("/usr/bin/false"));
        let err = measure_runs_alternating([&ok, &bad], 0, 3, 0, &[], Duration::from_secs(5))
            .expect_err("arm b fails");
        assert!(format!("{err:#}").starts_with("arm b: "), "{err:#}");
        let err = measure_runs_alternating([&bad, &ok], 1, 3, 1, &[], Duration::from_secs(5))
            .expect_err("arm a fails in the warmup");
        assert!(format!("{err:#}").starts_with("arm a: "), "{err:#}");
    }
}
