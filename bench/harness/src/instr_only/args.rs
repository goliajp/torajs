//! The flags of `run --instr-only`, in its two forms: one build measured
//! once (`--tr`, `--artifact-dir`), or two builds alternated (`--side`
//! twice, `--passes`).

use std::path::PathBuf;

use anyhow::{Context, Result};

/// One of the two builds an alternated run compares: the artifacts an
/// earlier run kept, and the `tr` whose `tr run` is measured.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Side {
    pub label: String,
    pub dir: PathBuf,
    /// `None` = no `torajs-run` rows for this pair
    pub tr: Option<PathBuf>,
}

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
    /// empty, or the reference build then the candidate
    pub sides: Vec<Side>,
    pub passes: u32,
    /// stage the reference in `s1/` and the candidate in `s0/`
    pub swap_slots: bool,
}

/// `label=DIR[,tr=PATH]`
pub(crate) fn parse_side(s: &str) -> Result<Side> {
    let (label, rest) = s
        .split_once('=')
        .with_context(|| format!("--side `{s}`: expected LABEL=DIR[,tr=PATH]"))?;
    let (dir, tr) = match rest.split_once(",tr=") {
        Some((d, t)) => (d, Some(PathBuf::from(t))),
        None => (rest, None),
    };
    anyhow::ensure!(
        !label.is_empty() && !dir.is_empty(),
        "--side `{s}`: empty label or dir"
    );
    Ok(Side {
        label: label.into(),
        dir: dir.into(),
        tr,
    })
}

fn positive(v: String, flag: &str) -> Result<u32> {
    v.parse::<u32>()
        .ok()
        .filter(|&n| n >= 1)
        .with_context(|| format!("{flag} requires a positive integer"))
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
            "--repeat" => a.repeat = positive(value(arg)?, arg)?,
            "--side" => a.sides.push(parse_side(&value(arg)?)?),
            "--passes" => a.passes = positive(value(arg)?, arg)?,
            "--swap-slots" => a.swap_slots = true,
            "--no-build" => a.no_build = true,
            "--no-save" => a.no_save = true,
            s if s.starts_with("--") => anyhow::bail!("unknown flag with --instr-only: {s}"),
            s => a.cases.push(s.to_string()),
        }
    }
    check(&a)?;
    Ok(a)
}

fn check(a: &Args) -> Result<()> {
    if a.sides.is_empty() {
        anyhow::ensure!(
            a.passes == 0 && !a.swap_slots,
            "--passes and --swap-slots need --side twice"
        );
        anyhow::ensure!(
            !a.no_build || a.artifact_dir.is_some(),
            "--no-build needs --artifact-dir (where an earlier run kept the artifacts)"
        );
        return Ok(());
    }
    anyhow::ensure!(
        a.sides.len() == 2,
        "--side is given exactly twice (reference, candidate)"
    );
    anyhow::ensure!(
        a.sides[0].label != a.sides[1].label,
        "the two sides need different labels"
    );
    anyhow::ensure!(a.passes >= 1, "--side needs --passes N");
    anyhow::ensure!(
        a.tr.is_none() && a.artifact_dir.is_none() && !a.no_build && a.repeat == 1,
        "--side runs kept artifacts only: --tr, --artifact-dir, --no-build and --repeat do not apply"
    );
    Ok(())
}
