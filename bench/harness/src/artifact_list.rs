//! `bench run --artifact-only`: compile every selected cell once,
//! untimed, and print each artifact's size and digest. Nothing runs and
//! no results file is written.

use anyhow::{Context, Result};
use std::path::Path;

use crate::bench::{self, Status};
use crate::case::Case;
use crate::runner::Runner;

/// One stdout line per cell:
/// `artifact <case> <runtime> <bytes|-> <sha256|-> <ok|skip|fail>`.
/// `true` when no cell failed to compile.
pub fn print(cases: &[Case], runners: &[Runner], workspace: &Path) -> Result<bool> {
    let work_dir =
        std::env::temp_dir().join(format!("torajs-bench-artifacts-{}", std::process::id()));
    std::fs::create_dir_all(&work_dir).context("creating work_dir")?;
    let mut all_ok = true;
    for c in cases {
        for r in runners {
            let o = bench::artifact_only(c, r, &work_dir, workspace)?;
            let status = match o.status {
                Status::Ok => "ok",
                Status::Skipped => "skip",
                Status::Failed => "fail",
            };
            all_ok &= o.is_ok();
            let bytes = o.artifact_bytes.map_or("-".into(), |b| b.to_string());
            let sha = o.artifact_sha256.as_deref().unwrap_or("-");
            println!("artifact {} {} {bytes} {sha} {status}", c.name, r.name);
            if let Some(e) = &o.error {
                eprintln!("  {} × {}: {e}", c.name, r.name);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work_dir);
    Ok(all_ok)
}
