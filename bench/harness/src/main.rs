mod aggregate;
mod artifact_cache;
mod artifact_list;
mod bench;
mod case;
mod compare;
mod exec;
mod hyperfine;
#[cfg(target_os = "macos")]
mod instr_only;
mod machine_probe;
mod macho;
mod outcome;
mod paired_arms;
mod passes;
mod phases;
mod release_tr;
mod report;
mod run_args;
mod run_step;
mod runner;
mod rusage;
#[cfg(target_os = "macos")]
mod rusage_darwin;
mod score;
#[cfg(test)]
mod testdir;
mod threads;
mod timings;
mod usage;
mod version_check;
mod version_probe;
mod vs_precheck;

use anyhow::{Context, Result};
use paired_arms::PairedArms;
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn bench_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("harness has parent dir")
        .to_path_buf()
}

/// Default `bench-harness run` runtime set — the **AOT-mode-only**
/// comparison that directly informs L1 vision #1 ("perf 远超 bun"):
/// torajs (real-native AOT) vs bun-aot (bundle-with-JSC "AOT") vs
/// rust and c (native ceiling; every case has both). `torajs-run`
/// rides along as the dev-loop view (steady-state cache-hit; matches
/// `tr run` ergonomics).
///
/// The JS runtimes appear in both of their modes — standalone
/// executable (bun-aot, deno-aot) and JIT from source (bun-jsc,
/// node-v8, deno-v8) — so a reader can compare against whichever one
/// they would otherwise have used. python stays behind `--all`: it is
/// half of the full wall-clock on its own and not a peer.
///
/// Every compiled comparator is run in two tiers, its default build
/// and its fastest (`<name>-fast`: the same toolchain with every
/// codegen option a user could turn on), so a ratio against it can be
/// read against either and never rests on an untuned comparator.
const DEFAULT_RUNTIMES: &[&str] = &[
    "torajs",
    "torajs-run",
    "rust",
    "rust-fast",
    "c",
    "c-fast",
    "go",
    "go-fast",
    "bun-aot",
    "bun-aot-fast",
    "bun-jsc",
    "node-v8",
    "deno-aot",
    "deno-v8",
];

fn main() -> ExitCode {
    timings::start();
    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str);
    let bench_dir = bench_root();

    match cmd {
        Some("list") => match list(&bench_dir) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => fatal(e),
        },
        Some("run") if args.iter().any(|a| a == "--instr-only") => {
            if let Some(c) = run_args::instr_only_conflict(&args[1..]) {
                return fatal_usage(c.into());
            }
            match instr_only_cmd(&bench_dir, &args[1..]) {
                Ok(true) => ExitCode::SUCCESS,
                Ok(false) => ExitCode::from(1),
                Err(e) => fatal(e),
            }
        }
        Some("run") => match run_cmd(&bench_dir, &args[1..]) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::from(1),
            Err(e) if e.downcast_ref::<run_args::Conflict>().is_some() => fatal_usage(e),
            Err(e) => fatal(e),
        },
        Some("compare") => match compare::compare(&args[1..]) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::from(1),
            Err(e) => fatal(e),
        },
        Some("score") => match score::score(&args[1..]) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::from(1),
            Err(e) => fatal(e),
        },
        None | Some("--help") | Some("-h") => {
            usage::print_usage();
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("error: unknown command `{other}`");
            usage::print_usage();
            ExitCode::from(2)
        }
    }
}

#[cfg(target_os = "macos")]
fn instr_only_cmd(bench_dir: &Path, args: &[String]) -> Result<bool> {
    instr_only::run(bench_dir, args)
}

#[cfg(not(target_os = "macos"))]
fn instr_only_cmd(_: &Path, _: &[String]) -> Result<bool> {
    anyhow::bail!("--instr-only reads the macOS kernel's instruction account")
}

fn fatal(e: anyhow::Error) -> ExitCode {
    eprintln!("error: {e:#}");
    ExitCode::from(1)
}

fn fatal_usage(e: anyhow::Error) -> ExitCode {
    eprintln!("error: {e:#}");
    ExitCode::from(2)
}

fn list(bench_dir: &Path) -> Result<()> {
    let workspace = bench_dir.parent().context("bench_dir has no parent")?;
    let runners = runner::load_all(&bench_dir.join("runners"))?;
    let cases = case::discover_all(&bench_dir.join("cases"))?;

    println!("runners ({}):", runners.len());
    for r in &runners {
        match r.detect_version(workspace) {
            Some(v) => println!("  {:<10} {}", r.name, v.trim()),
            None => println!("  {:<10} (not installed)", r.name),
        }
    }
    println!();
    println!("cases ({}):", cases.len());
    for c in &cases {
        println!("  {}", c.name);
    }
    Ok(())
}

fn run_cmd(bench_dir: &Path, args: &[String]) -> Result<bool> {
    let a = run_args::parse(args)?;
    let runners_all = runner::load_all(&bench_dir.join("runners"))?;
    let cases_all = case::discover_all(&bench_dir.join("cases"))?;
    // the calibration program is gcd1m's c source, so it takes gcd1m's args
    let calibration_args: Vec<String> = cases_all
        .iter()
        .find(|c| c.name == "gcd1m")
        .map(|c| c.args.clone())
        .unwrap_or_default();

    let cases: Vec<_> = if a.case_filter.is_empty() {
        cases_all
    } else {
        cases_all
            .into_iter()
            .filter(|c| a.case_filter.contains(&c.name))
            .collect()
    };
    if cases.is_empty() {
        anyhow::bail!("no cases match `{}`", a.case_filter.join(" "));
    }
    let runtime_filter = a.resolved_runtimes(DEFAULT_RUNTIMES);

    let c_runner = runners_all.iter().find(|r| r.name == "c").cloned();
    let runners: Vec<_> = match &runtime_filter {
        Some(filt) => runners_all
            .into_iter()
            .filter(|r| filt.contains(&r.name))
            .collect(),
        None => runners_all,
    };
    if runners.is_empty() {
        anyhow::bail!("no runners match the filter");
    }
    let control = match &a.control_tr {
        Some(tr) => Some(run_args::control_runner(&runners[0], tr)?),
        None => None,
    };

    let workspace = bench_dir.parent().context("bench_dir has no parent")?;

    // B-BENCH-VER — fail fast if any externally-provided runtime drifted
    // below its latest-stable floor. Policy: bench/latest-stable.toml.
    // In-tree runners (torajs / torajs-run) skip automatically — their
    // version IS git HEAD, not a downloaded toolchain. Bench numbers that
    // compare against an old node/bun/go/rust are self-deception; verify
    // before any timing.
    timings::span(timings::Item::VersionCheck, || {
        let floors = version_check::load_floors(&bench_dir.join("latest-stable.toml"))?;
        version_check::verify_versions(&runners, &floors, workspace)
    })?;

    // hardev bench B0 — bench MUST measure the real fat-LTO ship
    // binary. Since hardev devperf #1, the conformance runner builds
    // `target/iter/tr` (fast profile), so a bench run can no longer
    // assume `cargo run -p torajs-conformance` left a fresh
    // `target/release/tr` behind. The runner descriptors hardcode
    // `target/release/tr`; running against a stale/missing one would
    // silently measure the wrong thing (violates the first hard
    // rule). Force a release build up front — idempotent (cargo
    // no-ops in ~0.05 s when fresh, rebuilds when stale), so bench
    // always times the current ship binary.
    release_tr::ensure_release_tr(workspace)?;
    if a.artifact_only {
        return artifact_list::print(&cases, &runners, workspace);
    }

    let work_dir = env::temp_dir().join(format!("torajs-bench-{}", std::process::id()));
    std::fs::create_dir_all(&work_dir).context("creating work_dir")?;

    // hardev bench B2b — artifact-precheck. If every selected case's
    // torajs artifact content hash (SHA-256) is identical to the
    // baseline, the machine code is unchanged ⇒ no perf regression is
    // physically possible ⇒ skip the (minutes-long) timed runs
    // entirely (seconds). The instant ANY artifact differs / is
    // unknown we fall through to the full timed measurement, so
    // coverage is never reduced (first hard rule).
    //
    // The comparison MUST be on content hash, never on size alone:
    // Mach-O 16 KiB segment alignment absorbs small text-section
    // deltas, so equal size does NOT imply equal code (a size-only
    // precheck silently skipped timed runs across the Cluster E
    // inliner firing on 8 cases). Baselines written before
    // artifact_sha256 existed have no hash → those cases count as
    // unknown and force the timed run (re-record the baseline to
    // re-enable the fast path).
    if let Some(base_path) = &a.vs_baseline
        && timings::span(timings::Item::VsPrecheck, || {
            vs_precheck::vs_precheck(base_path, &cases, &runners, &work_dir, workspace)
        })?
    {
        let _ = std::fs::remove_dir_all(&work_dir);
        return Ok(true);
    }

    let mut report = report::Report::new(bench_dir, a.head_sha.as_deref())?;
    report.runs = a.runs;
    let seed = a.seed.unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1)
    });
    report.pass_order_seed = seed;
    eprintln!("→ pass order seed {seed}");
    let calibration_bin = match &c_runner {
        Some(c) => timings::span(timings::Item::Calibration, || {
            passes::build_calibration(
                c,
                &bench_dir.join("cases/gcd1m/main.c"),
                &calibration_args,
                &work_dir,
            )
        })?,
        None => None,
    };
    let cache = artifact_cache::Cache::new(workspace.join(artifact_cache::DIR));
    let (checked, mut cache_record) = timings::span(timings::Item::ArtifactCacheCheck, || {
        artifact_cache::prepare(&cache, &cases, &runners, workspace, seed)
    })?;
    eprintln!(
        "→ artifact cache {}: evicted {} ({} bytes), {} entries",
        cache.dir().display(),
        cache_record.evicted_entries,
        cache_record.evicted_bytes,
        cache_record.entries_found,
    );
    for r in &cache_record.runners {
        eprintln!(
            "  {}: {} entries, spot check {:?}",
            r.runner, r.entries_found, r.check
        );
    }
    let passes = passes::Passes {
        cases: &cases,
        runners: &runners,
        runs: a.runs,
        work_dir: &work_dir,
        workspace,
        seed,
        calibration_bin,
        cache: Some(&checked),
        control: control.as_ref(),
    }
    .run();
    let (rows, calibration) = match passes {
        Ok(r) => r,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&work_dir);
            return Err(e);
        }
    };
    report.calibration = calibration;
    cache_record.count_rows(&rows);
    report.artifact_cache = Some(cache_record);
    let mut all_ok = machine_probe::clean_run(&report.calibration);
    for outcome in rows {
        if !outcome.is_ok() {
            all_ok = false;
        }
        report.push(outcome);
    }
    if let (Some(tr), Some(c)) = (&a.control_tr, &control) {
        let version = c.detect_version(workspace);
        let head = a.control_head_sha.clone();
        report.paired_arms = Some(PairedArms::new(tr, head, version, &report.rows));
    }

    report.print_table();
    report.timings = timings::finish();
    if !a.no_save {
        let path = report.write_json(&bench_dir.join("results"))?;
        eprintln!("results: {}", path.display());
    }

    let _ = std::fs::remove_dir_all(&work_dir);
    Ok(all_ok)
}
