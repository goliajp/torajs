//! `bench run --instr-only`: the readings that need no quiet machine.
//!
//! Per case, `tr build` runs once, the built program once and `tr run`
//! once, each started with ASLR off and `fixed_entropy.dylib` inserted;
//! nothing is calibrated, warmed up or timed. A row carries the run's
//! instruction count, its work (minus the `startup` case's reading of
//! the same runtime in the same file), the artifact's bytes and digest,
//! the stdout check and the status. The timed path is not touched.

mod cell;
mod launcher;
mod row;
mod spawn;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};

use crate::outcome::Status;
use row::{InstrReport, Row, STARTUP, Wall};

const TR_TEMPLATE: &str = "{workspace}/target/release/tr";

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Args {
    pub cases: Vec<String>,
    pub head_sha: Option<String>,
    pub tr: Option<PathBuf>,
    pub artifact_dir: Option<PathBuf>,
    pub no_build: bool,
    pub out: Option<PathBuf>,
    pub no_save: bool,
    pub repeat: u32,
}

pub(crate) fn parse(args: &[String]) -> Result<Args> {
    let mut a = Args {
        repeat: 1,
        ..Args::default()
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = |flag: &str| {
            it.next()
                .cloned()
                .with_context(|| format!("{flag} requires a value"))
        };
        match arg.as_str() {
            "--instr-only" => {}
            "--head-sha" => a.head_sha = Some(value(arg)?),
            "--tr" => a.tr = Some(value(arg)?.into()),
            "--artifact-dir" => a.artifact_dir = Some(value(arg)?.into()),
            "--out" => a.out = Some(value(arg)?.into()),
            "--repeat" => {
                a.repeat = value(arg)?
                    .parse::<u32>()
                    .ok()
                    .filter(|&n| n >= 1)
                    .context("--repeat requires a positive integer")?
            }
            "--no-build" => a.no_build = true,
            "--no-save" => a.no_save = true,
            s if s.starts_with("--") => anyhow::bail!("unknown flag with --instr-only: {s}"),
            s => a.cases.push(s.to_string()),
        }
    }
    anyhow::ensure!(
        !a.no_build || a.artifact_dir.is_some(),
        "--no-build needs --artifact-dir (where an earlier run kept the artifacts)"
    );
    Ok(a)
}

/// The selected cases, `startup` always among them (every work reading
/// subtracts it).
fn select(all: Vec<crate::case::Case>, names: &[String]) -> Result<Vec<crate::case::Case>> {
    if names.is_empty() {
        return Ok(all);
    }
    let picked: Vec<_> = all
        .into_iter()
        .filter(|c| c.name == STARTUP || names.contains(&c.name))
        .collect();
    anyhow::ensure!(
        picked.iter().any(|c| c.name != STARTUP) || names.iter().any(|n| n == STARTUP),
        "no cases match `{}`",
        names.join(" ")
    );
    Ok(picked)
}

/// The runner's command with the measured `tr` in place of the
/// workspace's.
fn template(
    runners: &[crate::runner::Runner],
    name: &str,
    compile: bool,
    tr: &str,
) -> Result<String> {
    let r = runners
        .iter()
        .find(|r| r.name == name)
        .with_context(|| format!("no `{name}` runner"))?;
    let t = if compile {
        r.compile
            .clone()
            .with_context(|| format!("`{name}` has no compile step"))?
    } else {
        r.run.clone()
    };
    Ok(t.replace(TR_TEMPLATE, tr))
}

pub(crate) fn run(bench_dir: &Path, args: &[String]) -> Result<bool> {
    let a = parse(args)?;
    let workspace = bench_dir.parent().context("bench_dir has no parent")?;
    let cases = select(
        crate::case::discover_all(&bench_dir.join("cases"))?,
        &a.cases,
    )?;
    let runners = crate::runner::load_all(&bench_dir.join("runners"))?;
    let tr = match &a.tr {
        Some(t) => std::fs::canonicalize(t).with_context(|| format!("--tr {}", t.display()))?,
        None => {
            crate::release_tr::ensure_release_tr(workspace)?;
            workspace.join("target/release/tr")
        }
    };
    let tr_s = tr.to_string_lossy().into_owned();
    // fixed-length names: the paths are in argv, whose length moves the stack
    let work = std::env::temp_dir().join(format!("torajs-instr-{:010}", std::process::id()));
    std::fs::create_dir_all(&work).context("creating work dir")?;
    let artifact_dir = match &a.artifact_dir {
        Some(d) => {
            std::fs::create_dir_all(d)?;
            std::fs::canonicalize(d)?
        }
        None => work.clone(),
    };
    let lib = launcher::build(&work)?;
    let ctx = cell::Ctx {
        compile: template(&runners, "torajs", true, &tr_s)?,
        aot_run: template(&runners, "torajs", false, &tr_s)?,
        tr_run: template(&runners, "torajs-run", false, &tr_s)?,
        env: launcher::env(&lib),
        io_dir: work.clone(),
        artifact_dir,
        build: !a.no_build,
        repeat: a.repeat,
        workspace: workspace.to_string_lossy().into_owned(),
        build_s: Default::default(),
        run_s: Default::default(),
    };
    let report = measure_all(&ctx, &cases, &a, tr_s, bench_dir);
    let _ = std::fs::remove_dir_all(&work);
    finish(report?, &a, bench_dir)
}

fn measure_all(
    ctx: &cell::Ctx,
    cases: &[crate::case::Case],
    a: &Args,
    tr: String,
    bench_dir: &Path,
) -> Result<InstrReport> {
    let started_at = crate::report::now_iso8601();
    let t0 = Instant::now();
    let mut rows: Vec<Row> = Vec::with_capacity(cases.len() * 2);
    for c in cases {
        rows.extend(cell::measure(ctx, c));
    }
    let total_s = t0.elapsed().as_secs_f64();
    row::fill_work(&mut rows);
    let base = crate::report::Report::new(bench_dir, a.head_sha.as_deref())?;
    Ok(InstrReport {
        mode: "instr-only",
        started_at,
        host: base.host,
        git_sha: base.git_sha,
        tr,
        aslr: "off",
        fixed_entropy: true,
        reused_artifacts: a.no_build,
        repeat: a.repeat,
        wall: Wall {
            build_s: ctx.build_s.get(),
            run_s: ctx.run_s.get(),
            total_s,
        },
        rows,
    })
}

fn finish(report: InstrReport, a: &Args, bench_dir: &Path) -> Result<bool> {
    let mut ok = true;
    for r in &report.rows {
        let mark = match r.status {
            Status::Ok => "ok",
            Status::Skipped => "skip",
            Status::Failed => {
                ok = false;
                "fail"
            }
        };
        let n = |v: Option<u64>| v.map_or("-".into(), |v| v.to_string());
        let w = r.work_instructions.map_or("-".into(), |v| v.to_string());
        println!(
            "instr {} {} {} {w} {mark}",
            r.case,
            r.runtime,
            n(r.instructions)
        );
        if let Some(e) = &r.error {
            eprintln!("  {} × {}: {e}", r.case, r.runtime);
        }
    }
    let w = &report.wall;
    eprintln!(
        "→ instr-only wall {:.1}s (tr build {:.1}s, runs {:.1}s)",
        w.total_s, w.build_s, w.run_s
    );
    if !a.no_save {
        let path = match &a.out {
            Some(p) => p.clone(),
            None => default_out(&report, &bench_dir.join("results/instr-only")),
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, serde_json::to_string_pretty(&report)?)
            .with_context(|| format!("writing {}", path.display()))?;
        eprintln!("results: {}", path.display());
    }
    Ok(ok)
}

/// `<date>-<host>-<sha7>.json` under `dir`, `-rN` appended when taken.
fn default_out(r: &InstrReport, dir: &Path) -> PathBuf {
    let date = r.started_at.split('T').next().unwrap_or("undated");
    let host = r.host.split('.').next().unwrap_or(&r.host);
    let sha = r
        .git_sha
        .as_deref()
        .map_or("nogit".into(), |s| s.chars().take(7).collect::<String>());
    let base = format!("{date}-{host}-{sha}");
    let first = dir.join(format!("{base}.json"));
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| dir.join(format!("{base}-r{n}.json")))
        .find(|p| !p.exists())
        .expect("an unused name")
}
