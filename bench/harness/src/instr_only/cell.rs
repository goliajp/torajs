//! One case: `tr build` once, then the built program and `tr run`,
//! each `repeat` times (once by default), the least instruction count
//! kept.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::Result;

use super::launcher;
use super::row::Row;
use super::spawn::{self, Exit};
use crate::bench::{out_name, preview};
use crate::case::{Case, stdout_matches};
use crate::exec::PER_EXEC_TIMEOUT;
use crate::outcome::Status;
use crate::runner::{TemplateContext, split_cmd};

/// What every case of one run shares.
pub(crate) struct Ctx {
    /// the runner templates with `{workspace}/target/release/tr`
    /// replaced by the `tr` under measurement
    pub compile: String,
    pub aot_run: String,
    pub tr_run: String,
    pub env: Vec<(String, String)>,
    /// stdout and stderr files of the measured processes
    pub io_dir: PathBuf,
    pub artifact_dir: PathBuf,
    /// `false` = the artifacts in `artifact_dir` were built earlier
    pub build: bool,
    /// measured runs per process; the reading kept is the smallest
    pub repeat: u32,
    pub workspace: String,
    /// wall seconds spent in `tr build` and in the measured runs
    pub build_s: Cell<f64>,
    pub run_s: Cell<f64>,
}

/// One process's exit, output and whether the entropy library was in it.
struct Ran {
    exit: Exit,
    stdout: String,
    stderr: String,
    fixed: bool,
}

fn exec(ctx: &Ctx, cmd: &str, spent: &Cell<f64>) -> Result<Ran> {
    let t = Instant::now();
    let ran = exec_inner(ctx, cmd);
    spent.set(spent.get() + t.elapsed().as_secs_f64());
    ran
}

fn exec_inner(ctx: &Ctx, cmd: &str) -> Result<Ran> {
    let argv = split_cmd(cmd);
    let (out, err) = (ctx.io_dir.join("stdout"), ctx.io_dir.join("stderr"));
    let exit = spawn::run(&argv, &ctx.env, &out, &err, PER_EXEC_TIMEOUT)?;
    let stdout = String::from_utf8_lossy(&std::fs::read(&out)?).into_owned();
    let raw = String::from_utf8_lossy(&std::fs::read(&err)?).into_owned();
    let (stderr, fixed) = launcher::strip_active(&raw);
    Ok(Ran {
        exit,
        stdout,
        stderr,
        fixed,
    })
}

fn with_args(cmd: String, args: &[String]) -> String {
    if args.is_empty() {
        cmd
    } else {
        format!("{cmd} {}", args.join(" "))
    }
}

/// The `torajs` row, then the `torajs-run` row.
pub(crate) fn measure(ctx: &Ctx, case: &Case) -> [Row; 2] {
    let mut aot = Row::new(&case.name, "torajs");
    let mut run = Row::new(&case.name, "torajs-run");
    let src = crate::runner::resolve_src(&case.dir, "main.ts");
    if !src.exists() {
        for r in [&mut aot, &mut run] {
            r.status = Status::Skipped;
            r.error = Some(format!("no source file: {}", src.display()));
        }
        return [aot, run];
    }
    let artifact = ctx.artifact_dir.join(out_name(&case.name, "torajs"));
    let tc = TemplateContext {
        src: src.to_string_lossy().into_owned(),
        out: artifact.to_string_lossy().into_owned(),
        case: case.name.clone(),
        workspace: ctx.workspace.clone(),
    };
    if let Err(e) = aot_row(ctx, case, &tc, &artifact, &mut aot) {
        aot.fail(format!("{e:#}"));
    }
    let cmd = with_args(tc.substitute(&ctx.tr_run), &case.args);
    if let Err(e) = run_row(ctx, case, &cmd, &mut run) {
        run.fail(format!("{e:#}"));
    }
    [aot, run]
}

fn aot_row(
    ctx: &Ctx,
    case: &Case,
    tc: &TemplateContext,
    artifact: &Path,
    row: &mut Row,
) -> Result<()> {
    if ctx.build {
        let b = exec(ctx, &tc.substitute(&ctx.compile), &ctx.build_s)?;
        if b.exit.code == Some(3) {
            row.status = Status::Skipped;
            row.error = Some(b.stderr.trim().to_string());
            return Ok(());
        }
        if b.exit.code != Some(0) {
            row.fail(format!("compile failed: {}", ended(&b)));
            return Ok(());
        }
        anyhow::ensure!(
            b.fixed,
            "fixed_entropy.dylib was not inserted into `tr build`"
        );
        row.build_instructions = Some(b.exit.instructions);
    }
    let bytes = std::fs::read(artifact)
        .map_err(|e| anyhow::anyhow!("reading {}: {e}", artifact.display()))?;
    row.artifact_bytes = Some(bytes.len() as u64);
    row.artifact_sha256 = Some(crate::artifact_cache::sha256_hex(&bytes));
    let cmd = with_args(tc.substitute(&ctx.aot_run), &case.args);
    run_row(ctx, case, &cmd, row)
}

fn run_row(ctx: &Ctx, case: &Case, cmd: &str, row: &mut Row) -> Result<()> {
    for i in 0..ctx.repeat.max(1) {
        let r = exec(ctx, cmd, &ctx.run_s)?;
        anyhow::ensure!(r.fixed, "fixed_entropy.dylib was not inserted into `{cmd}`");
        if row.instructions.is_none_or(|m| r.exit.instructions < m) {
            row.instructions = Some(r.exit.instructions);
            row.cycles = Some(r.exit.cycles);
        }
        if r.exit.code != Some(0) {
            row.fail(format!("run failed: {}", ended(&r)));
            return Ok(());
        }
        if i == 0 {
            check_stdout(case, &r.stdout, row);
        }
    }
    Ok(())
}

fn check_stdout(case: &Case, stdout: &str, row: &mut Row) {
    let matched = stdout_matches(case, stdout);
    row.stdout_match = Some(matched);
    if !matched {
        row.fail(format!(
            "stdout mismatch: got {:?}, want {:?} (tolerance={})",
            preview(stdout),
            preview(&case.expected_stdout),
            case.tolerance
        ));
    }
}

fn ended(r: &Ran) -> String {
    let how = match (r.exit.code, r.exit.signal) {
        (_, Some(s)) => format!("signal {s}"),
        (Some(c), None) => format!("exit code {c}"),
        (None, None) => "unknown exit".into(),
    };
    format!("{how} stderr={:?}", preview(r.stderr.trim()))
}
