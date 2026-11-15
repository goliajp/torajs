//! The environment of the measured processes: a fixed minimal set of
//! variables and libmalloc's nano zone off (with it on, the same
//! program's small blocks landed elsewhere from run to run even with
//! ASLR off, and its instruction count moved with them: an empty
//! program, 17M instructions, spread 120k over ten runs with it, 27k
//! without). `env` also inserts `fixed_entropy.dylib`, so std's HashMap
//! keys in the compiler (and the order its tables are walked in) are the
//! same on every run. The single-build form inserts it into every
//! process; the alternated form only into `tr run`, its built programs
//! get `base_env`.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

const SOURCE: &str = include_str!("../../native/fixed_entropy.c");

/// The line the library prints on stderr when it is loaded.
pub(crate) const ACTIVE_LINE: &str = "fixed-entropy active";

/// Compiles the library into `dir` and returns its path.
pub(crate) fn build(dir: &Path) -> Result<PathBuf> {
    let src = dir.join("fixed_entropy.c");
    let lib = dir.join("fixent.dylib");
    std::fs::write(&src, SOURCE).with_context(|| format!("writing {}", src.display()))?;
    let status = Command::new("cc")
        .args(["-O2", "-dynamiclib", "-o"])
        .arg(&lib)
        .arg(&src)
        .status()
        .context("spawning cc")?;
    anyhow::ensure!(status.success(), "cc fixed_entropy.c: {status}");
    Ok(lib)
}

/// PATH, HOME and TMPDIR from this process, then the nano zone off: the
/// size of the environment block moves the initial stack, so it is the
/// same few variables on every run.
pub(crate) fn base_env() -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = ["PATH", "HOME", "TMPDIR"]
        .iter()
        .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v)))
        .collect();
    env.push(("MallocNanoZone".into(), "0".into()));
    env
}

/// `base_env` with the library inserted.
pub(crate) fn env(lib: &Path) -> Vec<(String, String)> {
    let mut env = base_env();
    env.push((
        "DYLD_INSERT_LIBRARIES".into(),
        lib.to_string_lossy().into_owned(),
    ));
    env
}

/// `stderr` without the library's lines, and whether there was one: none
/// means the process ran with random keys, and its reading is not one.
pub(crate) fn strip_active(stderr: &str) -> (String, bool) {
    let mut seen = false;
    let mut rest = String::with_capacity(stderr.len());
    for line in stderr.split_inclusive('\n') {
        if line.trim_end_matches('\n') == ACTIVE_LINE {
            seen = true;
        } else {
            rest.push_str(line);
        }
    }
    (rest, seen)
}
