//! The results file of an alternated run: per cell and runtime, every
//! pass of both sides, each side's least and median reading after its
//! first pass, and which side failed when a pass did. Nothing here
//! judges a cell.

use serde::{Deserialize, Serialize};

use super::analysis::Analysis;
use super::meta::Meta;
use super::row::STARTUP;

/// One measured process.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Reading {
    pub instructions: u64,
    pub cycles: u64,
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub stdout_match: bool,
}

impl Reading {
    /// exited 0 with the expected stdout
    pub(crate) fn ok(&self) -> bool {
        self.code == Some(0) && self.stdout_match
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct SideCell {
    pub label: String,
    /// the staged artifact (`torajs` rows)
    pub artifact_sha256: Option<String>,
    /// in run order; `passes[0]` is the discarded first run
    pub passes: Vec<Reading>,
    /// least `instructions` of `passes[1..]`
    pub min: Option<u64>,
    /// median `instructions` of `passes[1..]` (mean of the two middle
    /// readings when their count is even)
    pub median: Option<f64>,
    /// `min` minus this side's `startup` min of the same runtime
    pub work: Option<i64>,
}

impl SideCell {
    /// the instruction counts of `passes[1..]`, failed passes left out: a
    /// process cut short reads low and would pass for the floor
    pub(crate) fn kept(&self) -> impl Iterator<Item = u64> + '_ {
        self.passes
            .iter()
            .skip(1)
            .filter(|r| r.ok())
            .map(|r| r.instructions)
    }

    pub(crate) fn set_stats(&mut self) {
        let mut v: Vec<u64> = self.kept().collect();
        v.sort_unstable();
        self.min = v.first().copied();
        let n = v.len();
        self.median = match n {
            0 => None,
            _ if n % 2 == 1 => Some(v[n / 2] as f64),
            _ => Some((v[n / 2 - 1] as f64 + v[n / 2] as f64) / 2.0),
        };
    }
}

/// Which side a failed row failed on. Failed passes, the discarded first
/// one included, never enter `min` or `median`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Failure {
    /// a candidate pass failed (non-zero exit, signal, wrong stdout, or
    /// the process could not be run), whatever the reference did
    FailedCandidate,
    /// only reference passes failed
    FailedReference,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct PairRow {
    pub case: String,
    /// `torajs` (the built program) or `torajs-run`
    pub runtime: String,
    /// `ok`, `skipped` or `failed`
    pub status: String,
    /// labels of the sides with a failed pass, the discarded first one
    /// included
    pub failed_sides: Vec<String>,
    /// reference first, candidate second
    pub sides: Vec<SideCell>,
    pub same_artifact: Option<bool>,
    /// the label of the side that ran first in the first kept pass; the
    /// start alternates from pass to pass after it
    pub first: Option<String>,
    /// candidate min minus reference min
    pub delta: Option<i64>,
    /// candidate median minus reference median
    pub median_delta: Option<f64>,
    pub failure: Option<Failure>,
    pub error: Option<String>,
}

impl PairRow {
    pub(crate) fn new(case: &str, runtime: &str, labels: [&str; 2]) -> Self {
        Self {
            case: case.into(),
            runtime: runtime.into(),
            status: "ok".into(),
            sides: labels
                .iter()
                .map(|l| SideCell {
                    label: (*l).into(),
                    ..SideCell::default()
                })
                .collect(),
            ..Self::default()
        }
    }

    /// Marks a pass of side `i` (0 reference, 1 candidate) failed.
    pub(crate) fn fail_side(&mut self, i: usize, msg: String) {
        self.status = "failed".into();
        self.error.get_or_insert(msg);
        let label = &self.sides[i].label;
        if !self.failed_sides.contains(label) {
            self.failed_sides.push(label.clone());
        }
    }

    /// `None` when no pass failed; a failed candidate pass outranks a
    /// failed reference pass.
    pub(crate) fn failure(&self) -> Option<Failure> {
        let has = |i: usize| self.failed_sides.contains(&self.sides[i].label);
        if has(1) {
            Some(Failure::FailedCandidate)
        } else if has(0) {
            Some(Failure::FailedReference)
        } else {
            None
        }
    }

    pub(crate) fn skip(&mut self, msg: String) {
        self.status = "skipped".into();
        self.error = Some(msg);
    }

    pub(crate) fn mins(&self) -> Option<(u64, u64)> {
        Some((self.sides[0].min?, self.sides[1].min?))
    }
}

/// Sets every side's `min`, `median` and `work`, and each row's
/// `delta`, `median_delta` and `failure`.
pub(crate) fn settle(rows: &mut [PairRow]) {
    for r in rows.iter_mut() {
        r.sides.iter_mut().for_each(SideCell::set_stats);
        r.delta = r.mins().map(|(a, b)| b as i64 - a as i64);
        r.median_delta = r.sides[0].median.zip(r.sides[1].median).map(|(a, b)| b - a);
        r.failure = r.failure();
    }
    let startup: Vec<(String, [Option<u64>; 2])> = rows
        .iter()
        .filter(|r| r.case == STARTUP)
        .map(|r| (r.runtime.clone(), [r.sides[0].min, r.sides[1].min]))
        .collect();
    for r in rows.iter_mut() {
        let Some((_, base)) = startup.iter().find(|(rt, _)| *rt == r.runtime) else {
            continue;
        };
        for (side, b) in r.sides.iter_mut().zip(base) {
            side.work = side.min.zip(*b).map(|(m, s)| m as i64 - s as i64);
        }
    }
}

/// The one-minute load average before the first cell, after each cell
/// and at the end.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Load {
    pub first: Option<f64>,
    pub last: Option<f64>,
    pub max: Option<f64>,
}

impl Load {
    pub(crate) fn sample(&mut self) {
        let Some(v) = crate::machine_probe::load1() else {
            return;
        };
        self.first.get_or_insert(v);
        self.last = Some(v);
        self.max = Some(self.max.map_or(v, |m| m.max(v)));
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct PairReport {
    pub mode: String,
    pub started_at: String,
    /// `hostname`, kept for readers that predate `machine`
    pub host: String,
    /// absent in files written before it existed
    #[serde(default)]
    pub machine: crate::report::machine::Machine,
    pub git_sha: Option<String>,
    pub meta: Meta,
    /// measured passes per side, the discarded first one not counted
    pub passes: u32,
    /// the `tr` behind each side's `torajs-run` rows, and its digest
    pub tr: Vec<Option<String>>,
    pub tr_sha256: Vec<Option<String>>,
    pub artifact_dirs: Vec<String>,
    /// the slot directory each side ran from, reference first
    pub slots: [String; 2],
    /// how the two sides take turns within a cell
    pub order: String,
    pub load1: Load,
    pub wall_s: f64,
    pub rows: Vec<PairRow>,
    pub analysis: Option<Analysis>,
}
