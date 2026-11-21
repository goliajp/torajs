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
            s if s.starts_with("--") => anyhow::bail!("unknown flag: {s}"),
            s => {
                a.case_filter.push(s.to_string());
                i += 1;
            }
        }
    }
    Ok(a)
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
