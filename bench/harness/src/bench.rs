use anyhow::Result;
use std::path::Path;

use crate::artifact_cache::{Cache, CellKey, Checked, Hit};
use crate::case::Case;
use crate::hyperfine::hyperfine_one;
pub use crate::outcome::{CacheRejected, RunOutcome, Status};
use crate::runner::{Runner, TemplateContext};
use exec_compile::{CompileError, exec_capture_status};
pub use exec_compile::{artifact_only, compile_once};
pub(crate) use replace::replace_with_copy;
use replace::{read_with_mode, replace_with_bytes};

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
    let mut outcome = RunOutcome::new(&case.name, &runner.name);
    // every external runner was detected before the run started, so a
    // failure here is a fault of this cell, not a missing comparator;
    // skipping it would drop the cell from the run without a trace
    let Some(version) = detected else {
        outcome.status = Status::Failed;
        outcome.error = Some(format!(
            "version probe failed: `{}` did not answer",
            runner.detect
        ));
        return Ok(outcome);
    };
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
        if let (Some(hit), Some(c), Some(k)) = (hit, cache, &key)
            && !take_hit(c, k, hit, &out_path, &mut outcome)?
        {
            return Ok(outcome);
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

/// Copies a hit's artifact to `{out}` and takes it only when the bytes
/// read from the entry have the digest recorded with it: the spot check
/// reads one entry's file per runner, and the bytes of every other entry
/// are first read here. An entry that cannot be read, or whose bytes
/// differ, is removed and the row left uncached, so the caller compiles.
/// `{out}` that cannot be written fails the row, as after a compile, and
/// keeps the entry. `false` = the row is finished.
fn take_hit(
    cache: &Cache,
    key: &CellKey,
    hit: Hit,
    out_path: &Path,
    outcome: &mut RunOutcome,
) -> Result<bool> {
    let read = read_with_mode(&hit.bin);
    let copied = read
        .as_ref()
        .ok()
        .map(|(bytes, _)| crate::artifact_cache::sha256_hex(bytes));
    match read {
        Ok((bytes, mode)) if copied.as_deref() == Some(hit.sha256.as_str()) => {
            if let Err(e) = replace_with_bytes(&bytes, mode, out_path) {
                outcome.status = Status::Failed;
                outcome.error = Some(format!("{e:#}"));
                return Ok(false);
            }
            outcome.compile_ms = Some(hit.compile_ms);
            outcome.cached = true;
        }
        _ => {
            cache.remove(key)?;
            outcome.cache_rejected = Some(CacheRejected {
                recorded: hit.sha256,
                copied,
            });
        }
    }
    Ok(true)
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

pub(crate) fn preview(s: &str) -> String {
    if s.len() > 80 {
        format!("{}…", &s[..80])
    } else {
        s.to_string()
    }
}

mod exec_compile;
mod replace;
#[cfg(test)]
mod tests;
