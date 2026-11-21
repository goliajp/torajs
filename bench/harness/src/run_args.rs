//! The arguments of `bench-harness run`.

use anyhow::{Context, Result};

#[derive(Debug, Default, PartialEq)]
pub struct RunArgs {
    pub case_filter: Vec<String>,
    pub runtime_filter: Option<Vec<String>>,
    pub no_save: bool,
    pub runs: usize,
    pub head_sha: Option<String>,
    pub self_only: bool,
    pub all_runtimes: bool,
    pub vs_baseline: Option<String>,
    pub seed: Option<u64>,
    pub artifact_only: bool,
    /// Another tree's release `tr`, timed in turn with this tree's.
    pub control_tr: Option<String>,
    /// The source the control `tr` was built from, stamped as given.
    pub control_head_sha: Option<String>,
}

/// Arguments that parse but do not go together; exit code 2.
#[derive(Debug)]
pub struct Conflict(pub String);

impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Conflict {}

/// `--control-tr` is the paired form alone: `--runtime torajs` and
/// nothing that skips or replaces the timed runs.
fn check_control(a: &RunArgs) -> Result<()> {
    let conflict = |m: &str| Err(Conflict(m.to_string()).into());
    if a.control_tr.is_none() {
        if a.control_head_sha.is_some() {
            return conflict("--control-head-sha needs --control-tr");
        }
        return Ok(());
    }
    if a.runtime_filter.as_deref() != Some(&["torajs".to_string()][..]) {
        return conflict("--control-tr needs `--runtime torajs` and no other runtime");
    }
    if a.artifact_only || a.vs_baseline.is_some() {
        return conflict("--control-tr does not go with --artifact-only or --vs");
    }
    Ok(())
}

/// `run` arguments that send it to `--instr-only` but also name a control
/// arm, which that mode does not have.
pub fn instr_only_conflict(args: &[String]) -> Option<Conflict> {
    args.iter()
        .any(|a| a == "--control-tr" || a == "--control-head-sha")
        .then(|| Conflict("--control-tr does not go with --instr-only".into()))
}

pub fn parse(args: &[String]) -> Result<RunArgs> {
    let mut a = RunArgs {
        runs: 1,
        ..RunArgs::default()
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--no-save" => {
                a.no_save = true;
                i += 1;
            }
            "--self" => {
                a.self_only = true;
                i += 1;
            }
            "--artifact-only" => {
                a.artifact_only = true;
                i += 1;
            }
            "--all" => {
                a.all_runtimes = true;
                i += 1;
            }
            "--vs" => {
                let v = args
                    .get(i + 1)
                    .context("--vs requires a baseline json path")?;
                a.vs_baseline = Some(v.clone());
                i += 2;
            }
            "--runs" => {
                let v = args
                    .get(i + 1)
                    .context("--runs requires a positive integer")?;
                a.runs = v
                    .parse::<usize>()
                    .ok()
                    .filter(|&n| n >= 1)
                    .context("--runs requires a positive integer")?;
                i += 2;
            }
            // The value that names the SOURCE, for a caller that
            // knows it. The runner's own `git rev-parse HEAD` answers
            // a different question whenever the tree did not arrive by
            // pull — see `report::git_sha`.
            "--head-sha" => {
                let v = args.get(i + 1).context("--head-sha requires a value")?;
                a.head_sha = Some(v.clone());
                i += 2;
            }
            "--runtime" => {
                let v = args.get(i + 1).context("--runtime requires a value")?;
                a.runtime_filter = Some(v.split(',').map(String::from).collect());
                i += 2;
            }
            "--seed" => {
                let v = args.get(i + 1).context("--seed requires an integer")?;
                a.seed = Some(v.parse::<u64>().context("--seed requires an integer")?);
                i += 2;
            }
            "--control-tr" => {
                let v = args.get(i + 1).context("--control-tr requires a path")?;
                a.control_tr = Some(v.clone());
                i += 2;
            }
            "--control-head-sha" => {
                let v = args
                    .get(i + 1)
                    .context("--control-head-sha requires a value")?;
                a.control_head_sha = Some(v.clone());
                i += 2;
            }
            s if s.starts_with("--") => anyhow::bail!("unknown flag: {s}"),
            s => {
                a.case_filter.push(s.to_string());
                i += 1;
            }
        }
    }
    check_control(&a)?;
    Ok(a)
}

/// The runtime name of the control arm's rows; tr's own runners are
/// never retried (`run_step::is_own_runtime`), and neither is this one.
pub const CONTROL_RUNTIME: &str = "torajs-ctl";

/// The control arm's runner: `main` with this tree's `tr` replaced by
/// `control_tr`, never cached, no compile phases.
pub fn control_runner(
    main: &crate::runner::Runner,
    control_tr: &str,
) -> Result<crate::runner::Runner> {
    let tr =
        std::fs::canonicalize(control_tr).with_context(|| format!("--control-tr {control_tr}"))?;
    anyhow::ensure!(tr.is_file(), "--control-tr {control_tr} is not a file");
    let tr = tr.to_string_lossy();
    let own = "{workspace}/target/release/tr";
    anyhow::ensure!(
        main.detect.contains(own) && main.compile.as_deref().is_some_and(|c| c.contains(own)),
        "runner `{}` does not build with {own}",
        main.name
    );
    Ok(crate::runner::Runner {
        name: CONTROL_RUNTIME.into(),
        detect: main.detect.replace(own, &tr),
        src_filename: main.src_filename.clone(),
        compile: main.compile.as_ref().map(|c| c.replace(own, &tr)),
        run: main.run.clone(),
        phases_env: None,
        cache: false,
    })
}

impl RunArgs {
    /// The runner names this run keeps; `None` keeps every runner.
    ///
    /// `--self` is the per-commit fast path: only the
    /// torajs runtimes (drop bun/node/go/rust/python — those are the
    /// SOTA cross-runtime comparison, a phase-close concern, not a
    /// per-commit regression gate). ~3–4× faster per-commit. Does NOT
    /// reduce coverage: the regression target is torajs vs its own
    /// baseline; phase-close still runs the default matrix
    /// An explicit `--runtime` always wins.
    ///
    /// `--all` adds python to the default set. Explicit `--runtime`
    /// always wins over both; `--self` already pinned the filter so it
    /// skips that branch.
    pub fn resolved_runtimes(&self, default: &[&str]) -> Option<Vec<String>> {
        if let Some(f) = &self.runtime_filter {
            return Some(f.clone());
        }
        if self.self_only {
            eprintln!(
                "→ --self: per-commit scope (torajs only; \
                 phase-close must run the default matrix)"
            );
            return Some(vec!["torajs".to_string(), "torajs-run".to_string()]);
        }
        if self.all_runtimes {
            eprintln!("→ --all: every runner (default set plus python)");
            return None;
        }
        eprintln!(
            "→ default runtimes: {} (pass --all to add python)",
            default.join(" · ")
        );
        Some(default.iter().map(|s| s.to_string()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<RunArgs> {
        parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_paired_segment_form_parses() {
        let a = p(&[
            "--head-sha",
            "abc",
            "--runs",
            "3",
            "--runtime",
            "torajs",
            "startup",
            "fib",
        ])
        .unwrap();
        assert_eq!(
            a,
            RunArgs {
                case_filter: vec!["startup".into(), "fib".into()],
                runtime_filter: Some(vec!["torajs".into()]),
                runs: 3,
                head_sha: Some("abc".into()),
                ..RunArgs::default()
            }
        );
    }

    #[test]
    fn flags_and_defaults() {
        let a = p(&[]).unwrap();
        assert_eq!((a.runs, a.seed, a.no_save), (1, None, false));
        let a = p(&[
            "--no-save",
            "--self",
            "--artifact-only",
            "--all",
            "--vs",
            "b.json",
            "--seed",
            "9",
            "--runtime",
            "rust,c",
        ])
        .unwrap();
        assert!(a.no_save && a.self_only && a.artifact_only && a.all_runtimes);
        assert_eq!(a.vs_baseline.as_deref(), Some("b.json"));
        assert_eq!(a.seed, Some(9));
        assert_eq!(a.runtime_filter, Some(vec!["rust".into(), "c".into()]));
    }

    #[test]
    fn errors_keep_their_wording() {
        let e = |args: &[&str]| format!("{:#}", p(args).unwrap_err());
        assert_eq!(e(&["--bogus"]), "unknown flag: --bogus");
        assert_eq!(e(&["--runs", "0"]), "--runs requires a positive integer");
        assert_eq!(e(&["--runs"]), "--runs requires a positive integer");
        assert!(e(&["--seed", "x"]).starts_with("--seed requires an integer"));
        assert_eq!(e(&["--vs"]), "--vs requires a baseline json path");
        assert_eq!(e(&["--head-sha"]), "--head-sha requires a value");
    }

    fn conflict(args: &[&str]) -> bool {
        p(args).unwrap_err().downcast_ref::<Conflict>().is_some()
    }

    #[test]
    fn the_control_arm_goes_with_runtime_torajs_alone() {
        let a = p(&[
            "--runtime",
            "torajs",
            "--control-tr",
            "/x/tr",
            "--control-head-sha",
            "abc",
            "startup",
        ])
        .unwrap();
        assert_eq!(a.control_tr.as_deref(), Some("/x/tr"));
        assert_eq!(a.control_head_sha.as_deref(), Some("abc"));
        assert!(conflict(&["--control-tr", "/x/tr"]));
        assert!(conflict(&[
            "--runtime",
            "torajs,bun-aot",
            "--control-tr",
            "/x/tr"
        ]));
        assert!(conflict(&["--runtime", "rust", "--control-tr", "/x/tr"]));
        assert!(conflict(&["--self", "--control-tr", "/x/tr"]));
        let paired = ["--runtime", "torajs", "--control-tr", "/x/tr"];
        assert!(conflict(&[&paired[..], &["--artifact-only"]].concat()));
        assert!(conflict(&[&paired[..], &["--vs", "b.json"]].concat()));
        assert!(conflict(&[
            "--runtime",
            "torajs",
            "--control-head-sha",
            "abc"
        ]));
        let instr: Vec<String> = ["--instr-only", "--control-tr", "/x/tr"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(instr_only_conflict(&instr).is_some());
        assert!(instr_only_conflict(&instr[..1]).is_none());
        // a missing value is a parse error, not a conflict
        assert!(!conflict(&["--runtime", "torajs", "--control-tr"]));
    }

    #[test]
    fn the_control_runner_swaps_the_tr_path() {
        let t = crate::testdir::TempDir::new("control-runner");
        let tr = t.0.join("tr");
        std::fs::write(&tr, "").unwrap();
        let main = crate::runner::Runner {
            name: "torajs".into(),
            detect: "{workspace}/target/release/tr --version".into(),
            src_filename: "main.ts".into(),
            compile: Some("{workspace}/target/release/tr build {src} -o {out}".into()),
            run: "{out}".into(),
            phases_env: Some("TORAJS_TIME_PHASES".into()),
            cache: true,
        };
        let c = control_runner(&main, &tr.to_string_lossy()).unwrap();
        let tr = std::fs::canonicalize(&tr).unwrap();
        assert_eq!(c.name, CONTROL_RUNTIME);
        assert_eq!(c.detect, format!("{} --version", tr.display()));
        assert_eq!(
            c.compile.as_deref(),
            Some(format!("{} build {{src}} -o {{out}}", tr.display()).as_str())
        );
        assert_eq!(
            (c.run.as_str(), c.phases_env, c.cache),
            ("{out}", None, false)
        );
        assert!(control_runner(&main, &t.0.join("none").to_string_lossy()).is_err());
        assert!(control_runner(&main, &t.0.to_string_lossy()).is_err());
    }

    #[test]
    fn runtime_resolution_order() {
        let d = ["torajs", "rust"];
        let explicit = p(&["--self", "--all", "--runtime", "c"]).unwrap();
        assert_eq!(explicit.resolved_runtimes(&d), Some(vec!["c".into()]));
        let own = p(&["--self", "--all"]).unwrap();
        assert_eq!(
            own.resolved_runtimes(&d),
            Some(vec!["torajs".into(), "torajs-run".into()])
        );
        assert_eq!(p(&["--all"]).unwrap().resolved_runtimes(&d), None);
        assert_eq!(
            p(&[]).unwrap().resolved_runtimes(&d),
            Some(vec!["torajs".into(), "rust".into()])
        );
    }
}
