//! The results file of an instructions-only run: one row per cell and
//! runtime, read by the same fields as a timed results file.

use serde::Serialize;

use crate::outcome::Status;

/// The case whose reading every other cell's work subtracts.
pub(crate) const STARTUP: &str = "startup";

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Row {
    pub case: String,
    /// `torajs` (the built program) or `torajs-run`
    pub runtime: String,
    pub status: Status,
    /// instructions retired by the measured run (the least of `repeat`)
    pub instructions: Option<u64>,
    pub cycles: Option<u64>,
    /// `instructions` minus the `startup` cell's of the same runtime in
    /// this file; `None` when either reading is missing
    pub work_instructions: Option<i64>,
    /// `tr build` of this cell (`torajs` rows), when it was built in
    /// this run
    pub build_instructions: Option<u64>,
    pub artifact_bytes: Option<u64>,
    pub artifact_sha256: Option<String>,
    pub stdout_match: Option<bool>,
    pub error: Option<String>,
}

impl Row {
    pub(crate) fn new(case: &str, runtime: &str) -> Self {
        Self {
            case: case.into(),
            runtime: runtime.into(),
            ..Self::default()
        }
    }

    pub(crate) fn fail(&mut self, msg: String) {
        self.status = Status::Failed;
        self.error = Some(msg);
    }
}

/// Fills `work_instructions` of every row whose runtime has a `startup`
/// reading in `rows`.
pub(crate) fn fill_work(rows: &mut [Row]) {
    let startup: Vec<(String, u64)> = rows
        .iter()
        .filter(|r| r.case == STARTUP)
        .filter_map(|r| Some((r.runtime.clone(), r.instructions?)))
        .collect();
    for r in rows.iter_mut() {
        let base = startup.iter().find(|(rt, _)| *rt == r.runtime);
        r.work_instructions = match (r.instructions, base) {
            (Some(i), Some((_, s))) => Some(i as i64 - *s as i64),
            _ => None,
        };
    }
}

/// Wall time of the run, split by what it was spent on.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Wall {
    pub build_s: f64,
    pub run_s: f64,
    pub total_s: f64,
}

#[derive(Debug, Serialize)]
pub(crate) struct InstrReport {
    pub mode: &'static str,
    pub started_at: String,
    /// `hostname`, kept for readers that predate `machine`
    pub host: String,
    pub machine: crate::report::machine::Machine,
    pub git_sha: Option<String>,
    /// the `tr` that built and ran every cell, and its digest
    pub tr: String,
    pub tr_sha256: Option<String>,
    pub aslr: &'static str,
    pub fixed_entropy: bool,
    /// the artifacts were built by an earlier run and only run here
    pub reused_artifacts: bool,
    /// measured runs per process (the smallest reading kept)
    pub repeat: u32,
    pub wall: Wall,
    pub rows: Vec<Row>,
}
