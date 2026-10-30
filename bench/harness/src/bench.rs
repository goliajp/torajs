use anyhow::{Context, Result};
use std::path::Path;

use crate::artifact_cache::{Cache, CellKey, Checked, Hit};
use crate::case::Case;
use crate::exec::{PER_EXEC_TIMEOUT, spawn_output_bounded};
use crate::hyperfine::hyperfine_one;
pub use crate::outcome::{CacheRejected, RunOutcome, Status};
use crate::runner::{Runner, TemplateContext, split_cmd};

/// The run command with the case's arguments appended.
fn with_args(cmd: &str, args: &[String]) -> String {
    if args.is_empty() {
        return cmd.to_string();
    }
    format!("{cmd} {}", args.join(" "))
}

/// Artifact file name padded to one length: the path is in the
/// child's argv, and argv length moves the initial stack, which moves
/// the measurement (Mytkowicz 2009). Every cell gets the same offset.
const OUT_NAME_LEN: usize = 56;

pub(crate) fn out_name(case: &str, runner: &str) -> String {
    let mut name = format!("{case}-{runner}");
    assert!(name.len() <= OUT_NAME_LEN, "artifact name too long: {name}");
    while name.len() < OUT_NAME_LEN {
        name.push('_');
    }
    name
}

fn file_sha256_hex(path: &Path) -> Option<String> {
    Some(crate::artifact_cache::sha256_hex(
        &std::fs::read(path).ok()?,
    ))
}

/// Pass 1 compiles (or takes a cached comparator artifact) and times the
/// compile; passes 2+ reuse that compile_ms, since source and compiler do
/// not change within one harness invocation. A cached comparator also
/// reuses pass 1's artifact; every other runner compiles again, untimed.
pub fn run_one(
    case: &Case,
    runner: &Runner,
    work_dir: &Path,
    workspace: &Path,
    cached_compile_ms: Option<f64>,
    pass: usize,
    cache: Option<&Checked>,
) -> Result<RunOutcome> {
    let src_path = crate::runner::resolve_src(&case.dir, &runner.src_filename);
    if !src_path.exists() {
        return Ok(RunOutcome::skip(
            &case.name,
            &runner.name,
            format!("no source file: {}", src_path.display()),
        ));
    }

    // the version is read again before every cell: a comparator that
    // upgraded during the run builds this cell with the new one
    let detected = match cache {
        Some(c) => c.detect(runner, workspace),
        None => runner.detect_version(workspace),
    };
    let Some(version) = detected else {
        return Ok(RunOutcome::skip(
            &case.name,
            &runner.name,
            format!("{} not detected", runner.name),
        ));
    };
    let mut outcome = RunOutcome::new(&case.name, &runner.name);
    // only a runner the cache check covered, still at the version it was
    // checked under, looks an entry up or stores one
    let at_check = cache.and_then(|c| c.version(&runner.name));
    if at_check.is_some_and(|v| v != version) {
        outcome.version_at_check = at_check.map(str::to_string);
    }
    let cache = cache
        .filter(|_| at_check == Some(version.as_str()))
        .map(|c| c.cache);

    let out_path = work_dir.join(out_name(&case.name, &runner.name));
    let ctx = TemplateContext {
        src: src_path.to_string_lossy().to_string(),
        out: out_path.to_string_lossy().to_string(),
        case: case.name.clone(),
        workspace: workspace.to_string_lossy().to_string(),
    };

    let key = cache.and_then(|_| CellKey::of(runner, case, &src_path, workspace, &version));
    outcome.runtime_version = Some(version);

    if let Some(compile_template) = &runner.compile {
        let build_path = match (cache, &key) {
            (Some(c), Some(_)) => c.build_path(&out_name(&case.name, &runner.name))?,
            _ => out_path.clone(),
        };
        let compile_cmd = TemplateContext {
            src: ctx.src.clone(),
            out: build_path.to_string_lossy().to_string(),
            case: ctx.case.clone(),
            workspace: ctx.workspace.clone(),
        }
        .substitute(compile_template);
        // Only cached comparators keep pass 1's artifact. Every other
        // runner builds `{out}` again each pass, so the cross-pass digest
        // check in `aggregate` still sees a nondeterministic link.
        let reused = key.is_some() && cached_compile_ms.is_some() && out_path.is_file();
        let hit = match (reused, cache, &key) {
            (false, Some(c), Some(k)) => c.lookup(k),
            _ => None,
        };
        let first = cached_compile_ms.is_none();
        outcome.compile_ms = cached_compile_ms;
        if let (Some(hit), Some(c), Some(k)) = (hit, cache, &key) {
            take_hit(c, k, hit, &out_path, &mut outcome)?;
        }
        if !outcome.cached && !reused {
            if !compile(case, runner, &compile_cmd, first, &mut outcome) {
                return Ok(outcome);
            }
            // a copy that fails ends this row, not the run
            if build_path != out_path
                && let Err(e) = replace_with_copy(&build_path, &out_path)
            {
                outcome.status = Status::Failed;
                outcome.error = Some(format!("{e:#}"));
                return Ok(outcome);
            }
        }
        // Compile produced an artifact at {out}; capture its byte size.
        if let Ok(meta) = std::fs::metadata(&out_path) {
            outcome.artifact_bytes = Some(meta.len());
            outcome.artifact_sha256 = file_sha256_hex(&out_path);
        }
        if first
            && !outcome.cached
            && let (Some(c), Some(k), Some(ms)) = (cache, &key, outcome.compile_ms)
        {
            let cell = crate::artifact_cache::cell_name(&case.name, &runner.name);
            c.store(&cell, k, &out_path, ms)?;
        }
        if first && let Some(shape) = crate::macho::shape_of(&out_path) {
            outcome.artifact_segments = Some(shape.segments);
            outcome.artifact_sections = Some(shape.sections);
            outcome.artifact_symbols = shape.symbols;
        }
    }

    let run_cmd = with_args(&ctx.substitute(&runner.run), &case.args);

    crate::run_step::run_cell(
        case,
        &runner.name,
        &run_cmd,
        pass,
        cached_compile_ms.is_none(),
        &mut outcome,
    );
    Ok(outcome)
}

/// Copies a hit's artifact to `{out}` and takes it only when the copy has
/// the digest recorded with the entry: the spot check reads one entry's
/// file per runner, and the bytes of every other entry are first read
/// here. A copy that differs, or that cannot be made, removes the entry
/// and leaves the row uncached, so the caller compiles.
fn take_hit(
    cache: &Cache,
    key: &CellKey,
    hit: Hit,
    out_path: &Path,
    outcome: &mut RunOutcome,
) -> Result<()> {
    let copied = replace_with_copy(&hit.bin, out_path)
        .ok()
        .and_then(|()| file_sha256_hex(out_path));
    if copied.as_deref() == Some(hit.sha256.as_str()) {
        outcome.compile_ms = Some(hit.compile_ms);
        outcome.cached = true;
    } else {
        cache.remove(key)?;
        outcome.cache_rejected = Some(CacheRejected {
            recorded: hit.sha256,
            copied,
        });
    }
    Ok(())
}

/// Puts a new copy of `from` at `to`. `to` is unlinked first: when a busy
/// probe redoes a cell, `to` is the binary that just ran, and copying over
/// it rewrites that same vnode (O_TRUNC), so the kernel's cached code
/// signature no longer matches the bytes and the next exec is SIGKILLed.
pub(crate) fn replace_with_copy(from: &Path, to: &Path) -> Result<()> {
    match std::fs::remove_file(to) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e).with_context(|| format!("removing {}", to.display())),
    }
    std::fs::copy(from, to)
        .with_context(|| format!("copying {} to {}", from.display(), to.display()))?;
    Ok(())
}

/// Builds the artifact at `{out}` and, on the first pass, times the
/// compile. `false` = the row is finished (skipped or failed).
fn compile(
    case: &Case,
    runner: &Runner,
    compile_cmd: &str,
    first: bool,
    outcome: &mut RunOutcome,
) -> bool {
    let compile_env: Vec<(String, String)> = Vec::new();
    match exec_capture_status(compile_cmd, &compile_env) {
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
    match hyperfine_one(
        compile_cmd,
        case.compile_warmup,
        case.compile_runs,
        &compile_env,
    ) {
        Ok(stats) => outcome.compile_ms = Some(stats.median_ms),
        Err(e) => {
            outcome.status = Status::Failed;
            outcome.error = Some(format!("hyperfine compile: {e:#}"));
            return false;
        }
    }
    if let Some(switch) = &runner.phases_env {
        outcome.compile_phases_ms = crate::phases::compile_phases(compile_cmd, switch);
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

/// Runs one compile command once, untimed; `true` when it succeeded.
pub(crate) fn compile_once(cmd: &str) -> bool {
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

pub(crate) fn preview(s: &str) -> String {
    if s.len() > 80 {
        format!("{}…", &s[..80])
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests;
