//! `bench run --vs <baseline.json>`: the artifact precheck that skips
//! the timed runs when no torajs artifact changed.

use anyhow::Result;
use std::path::Path;

use crate::{bench, case, compare, runner};

/// `true` when every selected case's torajs artifact
/// is content-hash-identical to the baseline's, so the timed runs can be
/// skipped.
pub(crate) fn vs_precheck(
    base_path: &str,
    cases: &[case::Case],
    runners: &[runner::Runner],
    work_dir: &Path,
    workspace: &Path,
) -> Result<bool> {
    let Some(tr_runner) = runners.iter().find(|r| r.name == "torajs") else {
        anyhow::bail!(
            "--vs needs the artifact-producing `torajs` runner in scope \
             (drop a conflicting --runtime, or add --self)"
        );
    };
    let base = compare::load_artifacts(base_path)?;
    let mut identical = 0usize;
    let mut changed: Vec<String> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    for c in cases {
        let cur = bench::artifact_only(c, tr_runner, work_dir, workspace)?;
        let base_hash = base
            .get(&(c.name.clone(), "torajs".to_string()))
            .cloned()
            .flatten();
        match (cur.artifact_sha256, base_hash) {
            (Some(ch), Some(bh)) if ch == bh => identical += 1,
            (Some(_), Some(_)) => changed.push(c.name.clone()),
            _ => unknown.push(c.name.clone()),
        }
    }
    if changed.is_empty() && unknown.is_empty() && identical > 0 {
        println!(
            "artifact precheck: all {identical} torajs artifact(s) \
             content-hash-identical to {base_path}\n  → machine code unchanged → \
             0 perf regression by construction → timed runs SKIPPED."
        );
        return Ok(true);
    }
    eprintln!(
        "→ artifact precheck: {identical} identical, {} changed, {} unknown \
         → artifact(s) differ/unknown, falling back to FULL timed measurement \
         (coverage preserved)",
        changed.len(),
        unknown.len()
    );
    for case in &changed {
        eprintln!("    changed: {case} (content hash differs)");
    }
    for case in &unknown {
        eprintln!(
            "    unknown: {case} (no hash in baseline / not in baseline / \
             compile skipped or failed)"
        );
    }
    Ok(false)
}
