//! Printing and saving an alternated run: one line per cell, the
//! analysis table and the results file.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::args::Args;
use super::pair_row::{Failure, PairReport, PairRow};

fn opt<T: ToString>(v: Option<T>) -> String {
    v.map_or("-".into(), |v| v.to_string())
}

fn status(r: &PairRow) -> String {
    match r.failure {
        Some(Failure::FailedCandidate) => "failed_candidate".into(),
        Some(Failure::FailedReference) => "failed_reference".into(),
        None => r.status.clone(),
    }
}

fn print_row(r: &PairRow) {
    println!(
        "pair {} {} {} {} {} {} {} {} {} {}",
        r.case,
        r.runtime,
        opt(r.sides[0].min),
        opt(r.sides[1].min),
        opt(r.delta),
        opt(r.sides[0].median),
        opt(r.sides[1].median),
        opt(r.median_delta),
        opt(r.first.as_deref()),
        status(r)
    );
    if let Some(e) = &r.error {
        eprintln!("  {} × {}: {e}", r.case, r.runtime);
    }
}

fn results_path(report: &PairReport, a: &Args, bench_dir: &Path) -> Option<PathBuf> {
    match (&a.out, a.no_save) {
        (_, true) => None,
        (Some(p), false) => Some(p.clone()),
        (None, false) => Some(super::default_out(
            &report.started_at,
            &report.host,
            report.git_sha.as_deref(),
            &bench_dir.join("results/instr-only"),
            "-pair",
        )),
    }
}

/// `true` when no row has a failed pass.
pub(crate) fn finish(report: &PairReport, a: &Args, bench_dir: &Path) -> Result<bool> {
    report.rows.iter().for_each(print_row);
    if let Some(an) = &report.analysis {
        super::analysis::print(an);
    }
    let l = &report.load1;
    eprintln!(
        "→ instr-only pair wall {:.1}s, load1 first {} last {} max {}",
        report.wall_s,
        opt(l.first),
        opt(l.last),
        opt(l.max)
    );
    let count = |f: Failure| report.rows.iter().filter(|r| r.failure == Some(f)).count();
    let (cand, refr) = (
        count(Failure::FailedCandidate),
        count(Failure::FailedReference),
    );
    eprintln!("→ failed rows: {cand} failed_candidate, {refr} failed_reference");
    if let Some(p) = results_path(report, a, bench_dir) {
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&p, serde_json::to_string_pretty(report)?)
            .with_context(|| format!("writing {}", p.display()))?;
        eprintln!("results: {}", p.display());
    }
    Ok(cand == 0 && refr == 0)
}
