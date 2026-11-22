//! The main arm against the control arm, cell by cell, in one results
//! file written with `--control-tr`.
//!
//! Each arm's startup is taken off its own rows, as each side's work is
//! read elsewhere. A single file's startup can sit high once; a reading
//! pooled over several files takes each arm's lowest startup across them
//! and recomputes the ratios from the rows, which carry everything used
//! here.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::bench::{RunOutcome, Status};
use crate::run_args::CONTROL_RUNTIME;

/// The order of the arms inside a cell (`rusage::alternate`, `passes::arms`).
pub const ORDER: &str = "abba-per-cell, start flips by pass and case index";
/// Work below this on either side gives no ratio.
pub const WORK_FLOOR_MS: f64 = 0.3;
const MAIN_RUNTIME: &str = "torajs";
const STARTUP: &str = "startup";

#[derive(Debug, Serialize)]
pub struct PairedArms {
    /// The control `tr` as given on the command line.
    pub control_tr: String,
    /// `None` when the file could not be read after the run.
    pub control_tr_sha256: Option<String>,
    /// First line of `<control tr> --version`; `None` when it did not answer.
    pub control_tr_version: Option<String>,
    /// `--control-head-sha` as given; `None` when not given.
    pub control_head_sha: Option<String>,
    pub order: &'static str,
    pub work_floor_ms: f64,
    /// Each arm's `startup` run_ms in this file; `None` when that row is
    /// missing or not ok.
    pub main_startup_ms: Option<f64>,
    pub control_startup_ms: Option<f64>,
    /// Both `startup` artifacts present and byte-identical.
    pub startup_identical: bool,
    /// (main run_ms − main startup) / (control run_ms − control startup)
    /// for every case but `startup`; `None` where either arm is not ok,
    /// either work is below `work_floor_ms`, or a startup is missing.
    pub ratio_by_cell: BTreeMap<String, Option<f64>>,
    /// Median of the non-null ratios; `None` when there are none.
    pub ratio_median: Option<f64>,
    /// Every case but `startup`, null ratio or not.
    pub cells: usize,
    /// The cases whose ratio is null, in row order.
    pub cells_null: Vec<String>,
    /// Cases (startup excluded) whose two artifacts have the same SHA-256;
    /// a missing digest on either side does not count.
    pub identical_cells: usize,
}

fn row<'a>(rows: &'a [RunOutcome], case: &str, runtime: &str) -> Option<&'a RunOutcome> {
    rows.iter().find(|r| r.case == case && r.runtime == runtime)
}

fn ok_ms(r: Option<&RunOutcome>) -> Option<f64> {
    r.filter(|r| r.status == Status::Ok).and_then(|r| r.run_ms)
}

fn same_artifact(a: Option<&RunOutcome>, b: Option<&RunOutcome>) -> bool {
    let sha = |r: Option<&RunOutcome>| r.and_then(|r| r.artifact_sha256.clone());
    matches!((sha(a), sha(b)), (Some(x), Some(y)) if x == y)
}

fn median(mut xs: Vec<f64>) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    xs.sort_by(f64::total_cmp);
    let n = xs.len();
    Some(if n % 2 == 1 {
        xs[n / 2]
    } else {
        (xs[n / 2 - 1] + xs[n / 2]) / 2.0
    })
}

impl PairedArms {
    pub fn new(
        control_tr: &str,
        control_head_sha: Option<String>,
        control_tr_version: Option<String>,
        rows: &[RunOutcome],
    ) -> Self {
        let main_su = row(rows, STARTUP, MAIN_RUNTIME);
        let ctl_su = row(rows, STARTUP, CONTROL_RUNTIME);
        let (main_startup_ms, control_startup_ms) = (ok_ms(main_su), ok_ms(ctl_su));
        let mut ratio_by_cell = BTreeMap::new();
        let mut cells_null = Vec::new();
        let mut identical_cells = 0;
        let cases = rows
            .iter()
            .filter(|r| r.runtime == MAIN_RUNTIME && r.case != STARTUP);
        for m in cases {
            let c = row(rows, &m.case, CONTROL_RUNTIME);
            if same_artifact(Some(m), c) {
                identical_cells += 1;
            }
            let work =
                |ms: Option<f64>, su: Option<f64>| Some(ms? - su?).filter(|w| *w >= WORK_FLOOR_MS);
            let ratio = match (
                work(ok_ms(Some(m)), main_startup_ms),
                work(ok_ms(c), control_startup_ms),
            ) {
                (Some(a), Some(b)) => Some(a / b),
                _ => None,
            };
            if ratio.is_none() {
                cells_null.push(m.case.clone());
            }
            ratio_by_cell.insert(m.case.clone(), ratio);
        }
        Self {
            control_tr: control_tr.to_string(),
            control_tr_sha256: std::fs::read(control_tr)
                .ok()
                .map(|b| crate::artifact_cache::sha256_hex(&b)),
            control_tr_version,
            control_head_sha,
            order: ORDER,
            work_floor_ms: WORK_FLOOR_MS,
            main_startup_ms,
            control_startup_ms,
            startup_identical: same_artifact(main_su, ctl_su),
            ratio_median: median(ratio_by_cell.values().flatten().copied().collect()),
            cells: ratio_by_cell.len(),
            ratio_by_cell,
            cells_null,
            identical_cells,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(case: &str, runtime: &str, ms: f64, sha: Option<&str>) -> RunOutcome {
        RunOutcome {
            case: case.into(),
            runtime: runtime.into(),
            run_ms: Some(ms),
            artifact_sha256: sha.map(String::from),
            ..RunOutcome::default()
        }
    }

    fn pa(rows: &[RunOutcome]) -> PairedArms {
        PairedArms::new("/nonexistent/tr", Some("abc".into()), None, rows)
    }

    #[test]
    fn ratios_take_each_arms_own_startup_off() {
        let rows = [
            r("startup", "torajs", 2.0, Some("s")),
            r("startup", "torajs-ctl", 1.0, Some("s")),
            r("a", "torajs", 12.0, Some("x")),
            r("a", "torajs-ctl", 11.0, Some("x")),
            r("b", "torajs", 7.0, Some("y")),
            r("b", "torajs-ctl", 6.0, Some("z")),
            r("c", "torajs", 32.0, None),
            r("c", "torajs-ctl", 21.0, None),
        ];
        let p = pa(&rows);
        assert_eq!(p.ratio_by_cell["a"], Some(1.0));
        assert_eq!(p.ratio_by_cell["b"], Some(1.0));
        assert_eq!(p.ratio_by_cell["c"], Some(1.5));
        assert_eq!(p.ratio_median, Some(1.0));
        assert_eq!((p.cells, p.identical_cells), (3, 1));
        assert!(p.cells_null.is_empty());
        assert_eq!(
            (p.main_startup_ms, p.control_startup_ms),
            (Some(2.0), Some(1.0))
        );
        assert!(p.startup_identical);
        assert_eq!(p.control_tr_sha256, None);
        assert_eq!(p.control_head_sha.as_deref(), Some("abc"));
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["order"], ORDER);
        assert_eq!(v["work_floor_ms"], 0.3);
    }

    #[test]
    fn an_even_count_takes_the_mean_of_the_middle_two() {
        assert_eq!(median(vec![1.04, 0.98, 1.0, 1.02]), Some(1.01));
        assert_eq!(median(Vec::new()), None);
    }

    #[test]
    fn null_cells() {
        let mut failed = r("f", "torajs-ctl", 9.0, Some("f"));
        failed.status = Status::Failed;
        let rows = [
            r("startup", "torajs", 1.0, Some("s")),
            r("startup", "torajs-ctl", 1.0, None),
            r("f", "torajs", 9.0, Some("f")),
            failed,
            r("tiny", "torajs", 1.2, None),
            r("tiny", "torajs-ctl", 1.5, None),
            r("lone", "torajs", 5.0, None),
            r("ok", "torajs", 3.0, None),
            r("ok", "torajs-ctl", 5.0, None),
        ];
        let p = pa(&rows);
        assert_eq!(p.cells_null, ["f", "tiny", "lone"]);
        assert_eq!(p.ratio_by_cell["ok"], Some(0.5));
        assert_eq!(p.ratio_median, Some(0.5));
        assert_eq!((p.cells, p.identical_cells), (4, 1));
        assert!(!p.startup_identical, "a missing digest is not identical");
        let v = serde_json::to_value(&p).unwrap();
        assert!(v["ratio_by_cell"]["f"].is_null());
    }

    #[test]
    fn a_report_without_a_control_arm_writes_null() {
        let t = crate::testdir::TempDir::new("paired-null");
        let bench = t.0.join("bench");
        std::fs::create_dir_all(&bench).unwrap();
        let report = crate::report::Report::new(&bench, Some("abc")).unwrap();
        let v = serde_json::to_value(&report).unwrap();
        assert!(v.as_object().unwrap().contains_key("paired_arms"));
        assert!(v["paired_arms"].is_null());
    }

    #[test]
    fn no_startup_row_nulls_every_cell() {
        let rows = [r("a", "torajs", 3.0, None), r("a", "torajs-ctl", 3.0, None)];
        let p = pa(&rows);
        assert_eq!(p.cells_null, ["a"]);
        assert_eq!((p.ratio_median, p.main_startup_ms), (None, None));
    }
}
