//! CLI argument parsing for the test262 runner.
//!
//! Extracted from main.rs to keep that file under the file-size.md
//! HARD RULE ≤ 500 LOC / file (known debt: still over until further
//! refactor; this extraction stops the bleed).

/// Fallback used when `std::thread::available_parallelism()` fails
/// (extremely rare — sandbox or truly minimal envs). Runtime callers
/// should prefer [`default_workers`].
pub const DEFAULT_WORKERS: usize = 8;
pub const DEFAULT_REPORT_BUGS: usize = 20;

/// Default worker count: one per logical core
/// (`std::thread::available_parallelism()`). On the 14-core runner
/// (rotation 719, same tree and tr): 10 workers 544.8 s, 14 workers
/// 512.6 s, with every one of the 53174 verdicts identical and the same
/// three `tr-timeout` cases — the clamp to 10 this replaced was chosen
/// before 12 or 14 had been measured. CLI `--workers N` overrides.
pub fn default_workers() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(DEFAULT_WORKERS)
}

pub struct Args {
    pub limit: Option<usize>,
    pub filter: Option<String>,
    pub workers: usize,
    pub report_bugs: usize,
    pub json_out: Option<String>,
    /// `--bugs-ndjson PATH` flag: dump every bug-classified case (the
    /// full set, not just the `--report-bugs` head) to PATH as one JSON
    /// object per line (`{"path","kind","msg"}`). Feeds root-cause
    /// clustering of the bug corpus — `kind` carries the exit code
    /// (138/139 = silent crash, 1 = loud fail, stdout-mismatch), `msg`
    /// the stderr first line (the substrate-gap signal).
    pub bugs_ndjson: Option<String>,
    /// `--incompat-ndjson PATH`: same shape as `--bugs-ndjson`, for the
    /// `incompatible` bucket instead. The stdout breakdown only carries
    /// the six `incompat_kind` prefixes and the sample list is capped at
    /// 30 per kind, so neither can answer "how much of the incompatible
    /// mass sits behind one substrate gap". This dumps every case so a
    /// downstream pass can cluster on `msg`.
    pub incompat_ndjson: Option<String>,
    /// `--dump-verdicts PATH`: write one `<rel-path>\t<outcome>` line per
    /// case. Two runs diffed against each other are what turns a sweep's
    /// aggregate delta ("passTotal -19") into an attributable list of
    /// cases that moved, which is the only way to tell a real regression
    /// from a by-design reclassification.
    pub dump_verdicts: Option<String>,
    /// `--no-cache` flag: skip the bun oracle cache (cache::lookup
    /// returns None even on disk hit). Default false → cache enabled.
    /// Useful for benchmarking the runner itself or after a corpus /
    /// harness change that hasn't yet invalidated the hash key.
    pub no_cache: bool,
    /// `--dump-src DIR` flag: also write each assembled source (typed
    /// harness + transformed case, byte-identical to the tmp file the
    /// worker executes) into DIR, named by the case path with `/`
    /// flattened to `__`. Feeds runner-isomorphic crash reproduction —
    /// rerunning the dumped file under `tr run` reproduces exactly
    /// what the worker ran. Use with `--filter` to keep DIR small.
    pub dump_src: Option<String>,

    /// `--head-sha SHA` flag: stamp SHA into the summary JSON's
    /// `headSha` instead of asking git. The runner's own git lookup
    /// describes the *directory it runs in*, which is not the same
    /// thing as the source the `tr` binary was built from: this
    /// project syncs its runner box by rsync, so that box's git HEAD
    /// can sit many commits behind the source actually under test.
    /// Callers that know the real sha pass it here.
    pub head_sha: Option<String>,
    /// `--code-entry PATH`: judge each case for the run-time source
    /// entry instead of running it (`code_entry`).
    pub code_entry: Option<String>,
    /// `--shard I/N`: only the cases whose index in the sorted list is
    /// `I-1` modulo `N`.
    pub shard: Option<(usize, usize)>,
    /// `--diff-verdicts OLD NEW`: diff two `--dump-verdicts` files
    /// instead of running anything (`verdict_diff`).
    pub diff_verdicts: Option<(String, String)>,
    /// `--sites PATH`: the new run's `--bugs-ndjson`, for the diff's
    /// per-case panic site.
    pub sites: Option<String>,
}

pub fn parse_args() -> Args {
    let mut limit: Option<usize> = None;
    let mut filter: Option<String> = None;
    let mut workers = default_workers();
    let mut report_bugs = DEFAULT_REPORT_BUGS;
    let mut json_out: Option<String> = None;
    let mut bugs_ndjson: Option<String> = None;
    let mut incompat_ndjson: Option<String> = None;
    let mut dump_verdicts: Option<String> = None;
    let mut no_cache = false;
    let mut dump_src: Option<String> = None;
    let mut head_sha: Option<String> = None;
    let mut code_entry: Option<String> = None;
    let mut shard: Option<(usize, usize)> = None;
    let mut diff_verdicts: Option<(String, String)> = None;
    let mut sites: Option<String> = None;
    let mut signal_dir: Option<String> = None;
    let mut iter = std::env::args().skip(1);
    while let Some(a) = iter.next() {
        match a.as_str() {
            "--limit" => limit = iter.next().and_then(|v| v.parse().ok()),
            "--filter" => filter = iter.next(),
            "--workers" => {
                if let Some(v) = iter.next().and_then(|v| v.parse().ok()) {
                    workers = v;
                }
            }
            "--report-bugs" => {
                if let Some(v) = iter.next().and_then(|v| v.parse().ok()) {
                    report_bugs = v;
                }
            }
            "--json" => json_out = iter.next(),
            "--bugs-ndjson" => bugs_ndjson = iter.next(),
            "--incompat-ndjson" => incompat_ndjson = iter.next(),
            "--dump-verdicts" => dump_verdicts = iter.next(),
            "--no-cache" => no_cache = true,
            "--dump-src" => dump_src = iter.next(),
            "--head-sha" => head_sha = iter.next(),
            "--code-entry" => code_entry = iter.next(),
            "--diff-verdicts" => {
                diff_verdicts = iter.next().zip(iter.next());
                if diff_verdicts.is_none() {
                    eprintln!("error: --diff-verdicts takes OLD NEW");
                    std::process::exit(2);
                }
            }
            "--sites" => sites = iter.next(),
            "--signal-dir" => signal_dir = iter.next(),
            "--shard" => {
                shard = iter.next().and_then(|v| {
                    let (i, n) = v.split_once('/')?;
                    let (i, n) = (i.parse().ok()?, n.parse().ok()?);
                    (1..=n).contains(&i).then_some((i, n))
                });
                if shard.is_none() {
                    eprintln!("error: --shard takes I/N with 1 <= I <= N");
                    std::process::exit(2);
                }
            }
            "-h" | "--help" => {
                let default_w = default_workers();
                eprintln!(
                    "torajs-test262 — run tc39/test262 against tr\n\n\
                     flags:\n  \
                     --limit N       only first N cases\n  \
                     --filter STR    cases whose path contains STR\n  \
                     --workers N     concurrency (default {default_w}, auto-detected via available_parallelism clamped to 10)\n  \
                     --report-bugs N list first N bug failures (default {DEFAULT_REPORT_BUGS})\n  \
                     --json PATH     also write machine-readable summary to PATH, and each case's wall time in ms (`<case>\\t<ms>`) to `<stem>-times.tsv` beside it\n  \
                     --bugs-ndjson PATH  dump every bug case (path/kind/msg) as ndjson for clustering\n  \
                     --incompat-ndjson PATH  same, for the incompatible bucket (stdout only shows kind counts + 30 samples/kind)\n  \
                     --dump-verdicts PATH  write `<case>\\t<outcome>` per case; diff two runs to attribute a sweep delta\n  \
                     --no-cache      bypass the bun oracle cache for this run\n  \
                     --dump-src DIR  also write each assembled source (harness + transformed case) into DIR\n  \
                     --head-sha SHA  stamp SHA as the summary's headSha (the runner's own git lookup describes the directory it runs in, not the source tr was built from)\n  \
                     --code-entry PATH  judge each case for the run-time source entry with `tr build` (no run, no bun) and write one line per case to PATH\n  \
                     --shard I/N     only the cases whose index in the sorted list is I-1 modulo N\n  \
                     --diff-verdicts OLD NEW  run nothing; print the cases that moved between two --dump-verdicts files (exit 1 if one left a pass bucket or became an internal error)\n  \
                     --sites PATH    with --diff-verdicts: the new run's --bugs-ndjson, for each case's panic site\n  \
                     --signal-dir DIR  leave a record per case a signal or the 30s deadline ends (stage, stderr, source, product) in DIR; default `torajs-test262-signals/<json stem>-<pid>` under the temp directory when --json is given"
                );
                std::process::exit(0);
            }
            other => {
                eprintln!("error: unknown arg `{other}`");
                std::process::exit(2);
            }
        }
    }
    // a sweep's output directory is often removed once it is merged,
    // so the default records go under the system temp directory
    let signal_dir = signal_dir.map(std::path::PathBuf::from).or_else(|| {
        let json = std::path::Path::new(json_out.as_deref()?);
        let stem = json.file_stem()?.to_string_lossy().into_owned();
        Some(
            std::env::temp_dir()
                .join("torajs-test262-signals")
                .join(format!("{stem}-{}", std::process::id())),
        )
    });
    if let Some(dir) = signal_dir {
        crate::signal_record::configure(dir, workers);
    }
    Args {
        limit,
        filter,
        workers,
        report_bugs,
        json_out,
        bugs_ndjson,
        incompat_ndjson,
        dump_verdicts,
        no_cache,
        dump_src,
        head_sha,
        code_entry,
        shard,
        diff_verdicts,
        sites,
    }
}
