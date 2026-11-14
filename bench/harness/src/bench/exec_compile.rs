//! Compiling one cell outside the timed path: the command itself, its
//! exit-code classification, and the artifact-only pass.

use anyhow::Result;
use std::path::Path;

use super::{RunOutcome, Status, file_sha256_hex, out_name, preview};
use crate::case::Case;
use crate::exec::{PER_EXEC_TIMEOUT, spawn_output_bounded};
use crate::hyperfine::hyperfine_one;
use crate::runner::{Runner, TemplateContext, split_cmd};
use crate::timings::{self, Item};

/// Runs one compile command once, untimed; `true` when it succeeded.
pub fn compile_once(cmd: &str) -> bool {
    exec_capture_status(cmd, &[]).is_ok()
}

/// hardev bench B2b — artifact-only pass: compile ONCE (no hyperfine,
/// no timed run) and capture the produced binary's byte size. Used by
/// the `--vs` artifact-precheck: if every case's artifact_bytes is
/// byte-identical to the baseline, the machine code is unchanged, so
/// there can be no perf regression *by construction* and the
/// expensive timed run is safely skipped (seconds, not minutes).
/// Falling back to the full timed `run_one` whenever an artifact
/// differs keeps coverage intact (first hard rule). Only meaningful
/// for runners that produce an artifact (the `torajs` AOT runner);
/// returns `artifact_bytes: None` otherwise.
pub fn artifact_only(
    case: &Case,
    runner: &Runner,
    work_dir: &Path,
    workspace: &Path,
) -> Result<RunOutcome> {
    let src_path = crate::runner::resolve_src(&case.dir, &runner.src_filename);
    let mut outcome = RunOutcome::new(&case.name, &runner.name);
    if !src_path.exists() {
        outcome.status = Status::Skipped;
        outcome.error = Some(format!("no source file: {}", src_path.display()));
        return Ok(outcome);
    }
    let Some(compile_template) = &runner.compile else {
        outcome.status = Status::Skipped;
        outcome.error = Some("runner has no compile step (no artifact)".into());
        return Ok(outcome);
    };
    let out_path = work_dir.join(out_name(&case.name, &runner.name));
    let ctx = TemplateContext {
        src: src_path.to_string_lossy().to_string(),
        out: out_path.to_string_lossy().to_string(),
        case: case.name.clone(),
        workspace: workspace.to_string_lossy().to_string(),
    };
    let compile_cmd = ctx.substitute(compile_template);
    let compile_env: Vec<(String, String)> = Vec::new();
    match exec_capture_status(&compile_cmd, &compile_env) {
        Ok(()) => {}
        Err(CompileError::NotYetImplemented(stderr)) => {
            outcome.status = Status::Skipped;
            outcome.error = Some(stderr);
            return Ok(outcome);
        }
        Err(CompileError::Real(msg)) => {
            outcome.status = Status::Failed;
            outcome.error = Some(format!("compile failed: {msg}"));
            return Ok(outcome);
        }
    }
    if let Ok(meta) = std::fs::metadata(&out_path) {
        outcome.artifact_bytes = Some(meta.len());
        outcome.artifact_sha256 = file_sha256_hex(&out_path);
    }
    Ok(outcome)
}

/// Builds the artifact at `{out}` and, on the first pass, times the
/// compile. `false` = the row is finished (skipped or failed).
pub(super) fn compile(
    case: &Case,
    runner: &Runner,
    compile_cmd: &str,
    first: bool,
    outcome: &mut RunOutcome,
) -> bool {
    let compile_env: Vec<(String, String)> = Vec::new();
    match timings::span(Item::CompileUntimed, || {
        exec_capture_status(compile_cmd, &compile_env)
    }) {
        Ok(()) => {}
        Err(CompileError::NotYetImplemented(stderr)) => {
            outcome.status = Status::Skipped;
            outcome.error = Some(stderr);
            return false;
        }
        Err(CompileError::Real(msg)) => {
            outcome.status = Status::Failed;
            outcome.error = Some(format!("compile failed: {msg}"));
            return false;
        }
    }
    if !first {
        remove_bun_build_scratch();
        return true;
    }
    match timings::span(Item::CompileTiming, || {
        hyperfine_one(
            compile_cmd,
            case.compile_warmup,
            case.compile_runs,
            &compile_env,
        )
    }) {
        Ok(stats) => outcome.compile_ms = Some(stats.median_ms),
        Err(e) => {
            outcome.status = Status::Failed;
            outcome.error = Some(format!("hyperfine compile: {e:#}"));
            return false;
        }
    }
    if let Some(switch) = &runner.phases_env {
        outcome.compile_phases_ms = timings::span(Item::CompilePhases, || {
            crate::phases::compile_phases(compile_cmd, switch)
        });
    }
    remove_bun_build_scratch();
    true
}

/// `bun build --compile` leaves `.HEX-NNNN.bun-build` scratch files in
/// cwd whatever --outfile says, and no env var moves them; across a full
/// run they pile up by the thousand (one session left 11,724 files /
/// 688 GB), so they go at the boundary that made them.
fn remove_bun_build_scratch() {
    let _ = std::fs::read_dir(".").map(|entries| {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.starts_with('.') && s.ends_with(".bun-build") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    });
}

/// Compile-step error categorized by exit code.
///
/// Exit code 3 is reserved as "not yet implemented" — the runner exists and
/// recognized the program as well-formed, but its compile pipeline doesn't
/// support this shape yet (cf. `tr build` during P3.x ramp). We treat these
/// as skip, not fail, so the scoreboard doesn't show torajs in red while the
/// AOT path is being grown feature by feature.
enum CompileError {
    NotYetImplemented(String),
    Real(String),
}

fn exec_capture_status(
    cmd: &str,
    env: &[(String, String)],
) -> std::result::Result<(), CompileError> {
    let parts = split_cmd(cmd);
    if parts.is_empty() {
        return Err(CompileError::Real("empty command".into()));
    }
    let args: Vec<&str> = parts[1..].iter().map(String::as_str).collect();
    let output = match spawn_output_bounded(&parts[0], &args, env, PER_EXEC_TIMEOUT) {
        Ok(o) => o,
        Err(e) => return Err(CompileError::Real(format!("spawning `{cmd}`: {e}"))),
    };
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if output.status.code() == Some(3) {
        Err(CompileError::NotYetImplemented(stderr))
    } else {
        Err(CompileError::Real(format!(
            "{} stderr={:?}",
            output.status,
            preview(&stderr)
        )))
    }
}
