//! `--side a=DIR[,tr=PATH] --side b=… --passes N`: two kept builds of the
//! same cases. Per cell and runtime the two sides' processes run in
//! turns, N + 1 times each, the side that starts alternating from pass
//! to pass and from row to row (a b, b a, a b, …); each side's first run
//! is discarded (a binary's first run after a pause reads high). Every
//! pass is saved; each side's least and median of the rest are reported
//! beside them. Nothing is judged here: the exit status only says
//! whether a pass failed.
//!
//! Built programs run without the entropy library (inserting it doubles
//! their spread); `tr run` runs with it, because its compile walks hash
//! tables whose order otherwise moves its count by tenths of a percent.
//!
//! Instruction counts are not free of machine load: with other work
//! running, every kept reading of one side of a row can shift together
//! (an A/A run with the same binary on both sides has read a `tr run`
//! row +0.675% apart). Read only runs taken on a quiet machine: the
//! one-minute load average (first, last and max over the run) is saved
//! in the results file for the caller to discard a run taken under
//! load.

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};

use super::args::Args;
use super::pair_row::{Load, PairReport, PairRow, Reading, settle};
use super::stage::{Staged, first_side, slot_names, stage};
use super::{analysis, launcher, meta, spawn};
use crate::bench::{out_name, preview};
use crate::case::{Case, stdout_matches};
use crate::exec::PER_EXEC_TIMEOUT;
use crate::runner::{TemplateContext, split_cmd};

const ENV_NOTE: &str = "ASLR off, MallocNanoZone=0 on both sides (regression \
     probe only, never a timing setting); torajs-run rows with fixed_entropy \
     inserted, torajs rows without";

const ORDER: &str = "start alternates by pass and by row (a b, b a, ...)";

struct Lane {
    runtime: &'static str,
    /// per side; `None` = the side has no command for this lane
    cmds: [Option<String>; 2],
    env: Vec<(String, String)>,
    /// the process must print the entropy library's line
    fixed: bool,
}

struct Ctx {
    io_dir: PathBuf,
    passes: u32,
    labels: [String; 2],
    /// the staged slot of each side, and the tr copied into it
    slots: [PathBuf; 2],
    trs: [Option<String>; 2],
    aot: String,
    tr_run: String,
    workspace: String,
    lib: PathBuf,
}

impl Ctx {
    fn new(
        work: &Path,
        workspace: &Path,
        runners: &[crate::runner::Runner],
        a: &Args,
        staged: [&Staged; 2],
    ) -> Result<Self> {
        let tpl = |name, compile| super::template(runners, name, compile, super::TR_TEMPLATE);
        Ok(Self {
            io_dir: work.to_path_buf(),
            passes: a.passes,
            labels: [a.sides[0].label.clone(), a.sides[1].label.clone()],
            slots: staged.map(|s| s.slot.clone()),
            trs: staged.map(|s| s.tr.clone()),
            aot: tpl("torajs", false)?,
            tr_run: tpl("torajs-run", false)?,
            workspace: lossy(workspace),
            lib: launcher::build(work)?,
        })
    }
}

pub(crate) fn run(bench_dir: &Path, a: &Args) -> Result<bool> {
    let workspace = bench_dir.parent().context("bench_dir has no parent")?;
    let cases = super::select(
        crate::case::discover_all(&bench_dir.join("cases"))?,
        &a.cases,
    )?;
    let runners = crate::runner::load_all(&bench_dir.join("runners"))?;
    let work = std::env::temp_dir().join(format!("torajs-pair-{:010}", std::process::id()));
    std::fs::create_dir_all(&work).context("creating work dir")?;
    let report = measure_all(bench_dir, workspace, &work, &cases, &runners, a);
    let _ = std::fs::remove_dir_all(&work);
    let mut report = report?;
    report.analysis = Some(analysis::analyse(&report.rows));
    report.machine.end();
    super::pair_out::finish(&report, a, bench_dir)
}

fn measure_all(
    bench_dir: &Path,
    workspace: &Path,
    work: &Path,
    cases: &[Case],
    runners: &[crate::runner::Runner],
    a: &Args,
) -> Result<PairReport> {
    let started_at = crate::report::now_iso8601();
    let machine = crate::report::machine::Machine::probe();
    let meta = meta::probe(ENV_NOTE)?;
    let t0 = Instant::now();
    let slots = slot_names(a.swap_slots);
    let s0 = stage(work, &slots[0], &a.sides[0], cases)?;
    let s1 = stage(work, &slots[1], &a.sides[1], cases)?;
    let ctx = Ctx::new(work, workspace, runners, a, [&s0, &s1])?;
    let mut load1 = Load::default();
    load1.sample();
    let mut rows = Vec::with_capacity(cases.len() * 2);
    for c in cases {
        rows.extend(case_rows(&ctx, c, rows.len()));
        load1.sample();
    }
    settle(&mut rows);
    Ok(PairReport {
        mode: "instr-only-pair".into(),
        started_at,
        host: crate::report::host(),
        machine,
        git_sha: crate::report::git_sha(bench_dir, a.head_sha.as_deref()),
        meta,
        passes: a.passes,
        tr: a.sides.iter().map(|s| s.tr.as_deref().map(lossy)).collect(),
        tr_sha256: vec![s0.tr_sha256, s1.tr_sha256],
        artifact_dirs: a.sides.iter().map(|s| lossy(&s.dir)).collect(),
        slots,
        order: ORDER.into(),
        load1,
        wall_s: t0.elapsed().as_secs_f64(),
        rows,
        analysis: None,
    })
}

fn lossy(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// The `torajs` row, then the `torajs-run` row; `at` is the first one's
/// index among all rows.
fn case_rows(ctx: &Ctx, c: &Case, at: usize) -> [PairRow; 2] {
    let src = crate::runner::resolve_src(&c.dir, "main.ts");
    if !src.exists() {
        return ["torajs", "torajs-run"].map(|rt| {
            let mut r = PairRow::new(&c.name, rt, [&ctx.labels[0], &ctx.labels[1]]);
            r.skip(format!("no source file: {}", src.display()));
            r
        });
    }
    let tcs = ctx.slots.clone().map(|slot| TemplateContext {
        src: src.to_string_lossy().into_owned(),
        out: slot
            .join(out_name(&c.name, "torajs"))
            .to_string_lossy()
            .into_owned(),
        case: c.name.clone(),
        workspace: ctx.workspace.clone(),
    });
    let aot = Lane {
        runtime: "torajs",
        cmds: [0, 1].map(|i| Some(tcs[i].substitute(&ctx.aot))),
        env: launcher::base_env(),
        fixed: false,
    };
    let run = Lane {
        runtime: "torajs-run",
        cmds: [0, 1].map(|i| {
            let tr = ctx.trs[i].as_ref()?;
            Some(tcs[i].substitute(&ctx.tr_run.replace(super::TR_TEMPLATE, tr)))
        }),
        env: launcher::env(&ctx.lib),
        fixed: true,
    };
    let artifacts = [0, 1].map(|i| PathBuf::from(&tcs[i].out));
    [
        measure_pair(ctx, c, &aot, Some(&artifacts), at),
        measure_pair(ctx, c, &run, None, at + 1),
    ]
}

/// Reads both sides' artifact digests; `false` = one is missing and the
/// row is skipped.
fn digest(row: &mut PairRow, arts: &[PathBuf; 2]) -> bool {
    for (side, p) in row.sides.iter_mut().zip(arts) {
        match std::fs::read(p) {
            Ok(b) => side.artifact_sha256 = Some(crate::artifact_cache::sha256_hex(&b)),
            Err(_) => {
                row.skip(format!("no artifact {}", p.display()));
                return false;
            }
        }
    }
    row.same_artifact = Some(row.sides[0].artifact_sha256 == row.sides[1].artifact_sha256);
    true
}

fn measure_pair(
    ctx: &Ctx,
    case: &Case,
    lane: &Lane,
    artifacts: Option<&[PathBuf; 2]>,
    at: usize,
) -> PairRow {
    let mut row = PairRow::new(&case.name, lane.runtime, [&ctx.labels[0], &ctx.labels[1]]);
    let [Some(c0), Some(c1)] = &lane.cmds else {
        row.skip("a side has no tr".into());
        return row;
    };
    if artifacts.is_some_and(|arts| !digest(&mut row, arts)) {
        return row;
    }
    row.first = Some(ctx.labels[first_side(at, 1)].clone());
    let cmds = [c0, c1].map(|c| with_args(c, &case.args));
    for pass in 0..=ctx.passes as usize {
        let f = first_side(at, pass);
        for i in [f, 1 - f] {
            match exec(ctx, lane, case, &cmds[i]) {
                Ok(r) => {
                    if !r.ok() {
                        row.fail_side(
                            i,
                            format!(
                                "{} pass {pass}: exit {:?} signal {:?} stdout_match {}",
                                ctx.labels[i], r.code, r.signal, r.stdout_match
                            ),
                        );
                    }
                    row.sides[i].passes.push(r);
                }
                Err(e) => {
                    row.fail_side(i, format!("{}: {e:#}", ctx.labels[i]));
                    return row;
                }
            }
        }
    }
    row
}

fn with_args(cmd: &str, args: &[String]) -> String {
    if args.is_empty() {
        cmd.to_string()
    } else {
        format!("{cmd} {}", args.join(" "))
    }
}

fn exec(ctx: &Ctx, lane: &Lane, case: &Case, cmd: &str) -> Result<Reading> {
    let argv = split_cmd(cmd);
    let (out, err) = (ctx.io_dir.join("stdout"), ctx.io_dir.join("stderr"));
    let exit = spawn::run(&argv, &lane.env, &out, &err, PER_EXEC_TIMEOUT)?;
    let stdout = String::from_utf8_lossy(&std::fs::read(&out)?).into_owned();
    let raw = String::from_utf8_lossy(&std::fs::read(&err)?).into_owned();
    let (stderr, fixed) = launcher::strip_active(&raw);
    anyhow::ensure!(
        fixed == lane.fixed,
        "fixed_entropy.dylib inserted={fixed}, expected {} in `{cmd}` (stderr {:?})",
        lane.fixed,
        preview(stderr.trim())
    );
    Ok(Reading {
        instructions: exit.instructions,
        cycles: exit.cycles,
        code: exit.code,
        signal: exit.signal,
        stdout_match: stdout_matches(case, &stdout),
    })
}
