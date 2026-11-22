//! A control arm: each case built a second time by another compiler and
//! timed in turn with the main runner's build inside the same cell.
//!
//! Both arms share the cell's place in the shuffled order and the probes
//! around it, so a cell judged busy runs again with both arms. Inside the
//! cell the measured runs alternate (`rusage::measure_runs_alternating`);
//! the arm that starts follows the case's fixed index and the pass, so
//! over three passes each arm of a case starts once or twice (three is
//! odd: 2:1 at best).
//!
//! The main arm builds first: on the first pass that includes its timed
//! compile, which the control arm does not do. The control arm's untimed
//! build comes after it, so the timed compile has ended before the other
//! build starts and both artifacts are written right before the runs.

use anyhow::Result;

use super::Passes;
use crate::bench::{self, Prepared, RunOutcome, Status};
use crate::case::Case;
use crate::exec::PER_EXEC_TIMEOUT;
use crate::run_step::{fill, verify_once};
use crate::runner::{Runner, split_cmd};
use crate::rusage::measure_runs_alternating;
use crate::timings::{self, Item};

/// The arm (0 = main, 1 = control) that runs first for the case at
/// `case_index` (its fixed place in the case list) on `pass`.
pub(super) fn start_arm(case_index: usize, pass: usize) -> usize {
    (case_index + pass) % 2
}

impl Passes<'_> {
    pub(super) fn arms(&self) -> usize {
        1 + usize::from(self.control.is_some())
    }

    /// One outcome per arm, main first, for the cell at `idx`.
    pub(super) fn run_unit(
        &self,
        c: &Case,
        r: &Runner,
        idx: usize,
        pass: usize,
        compile_cache: &[Option<f64>],
    ) -> Result<Vec<RunOutcome>> {
        let (wd, ws) = (self.work_dir, self.workspace);
        let Some(ctl) = self.control else {
            let o = bench::run_one(c, r, wd, ws, compile_cache[idx], pass, self.cache)?;
            return Ok(vec![o]);
        };
        // with a control arm the runner list is the main runner alone, so
        // `idx` is the case's index
        let cached = compile_cache[idx * 2];
        let first = cached.is_none();
        let main = bench::prepare(c, r, wd, ws, cached, first, self.cache)?;
        let control = bench::prepare(c, ctl, wd, ws, None, false, self.cache)?;
        Ok(run_pair(c, [main, control], first, start_arm(idx, pass)))
    }
}

/// The run step of both arms: each one's checked run (the starting arm
/// first), then the measured runs in turn. A failure in one arm ends the
/// cell for both, so no row carries a reading its pair lacks.
fn run_pair(case: &Case, built: [Prepared; 2], first_pass: bool, start: usize) -> Vec<RunOutcome> {
    let mut outs = Vec::with_capacity(2);
    let mut cmds = Vec::with_capacity(2);
    for p in built {
        match p {
            Prepared::Ready(o, cmd) => {
                outs.push(o);
                cmds.push(cmd);
            }
            Prepared::Done(o) => outs.push(o),
        }
    }
    if let Some(bad) = outs.iter().position(|o| o.status != Status::Ok) {
        end_other(&mut outs, bad);
        return outs;
    }
    for arm in [start, 1 - start] {
        if let Err(m) = verify_once(case, &cmds[arm], first_pass, &mut outs[arm]) {
            outs[arm].status = Status::Failed;
            outs[arm].error = Some(m);
            end_other(&mut outs, arm);
            return outs;
        }
    }
    let argv: Vec<Vec<String>> = cmds.iter().map(|c| split_cmd(c)).collect();
    let (warmup, runs) = (case.run_warmup, case.run_runs);
    match measure_runs_alternating(
        [&argv[0], &argv[1]],
        warmup,
        runs,
        start,
        &[],
        PER_EXEC_TIMEOUT,
    ) {
        Ok(stats) => {
            for (o, s) in outs.iter_mut().zip(stats) {
                timings::add(Item::WarmupRuns, s.warmup_spent, warmup.into());
                timings::add(Item::TimedRuns, s.timed_spent, runs.into());
                fill(o, s);
            }
        }
        Err(e) => {
            for o in &mut outs {
                o.status = Status::Failed;
                o.error = Some(format!("timed run: {e:#}"));
            }
        }
    }
    outs
}

/// The arm that did not end at `bad`, when it had not ended itself, gets
/// the same status and no reading.
fn end_other(outs: &mut [RunOutcome], bad: usize) {
    let (status, name) = (outs[bad].status, outs[bad].runtime.clone());
    let other = &mut outs[1 - bad];
    if other.status == Status::Ok {
        other.status = status;
        other.error = Some(format!("the other arm ({name}) ended this cell"));
    }
}

#[cfg(test)]
mod tests;
