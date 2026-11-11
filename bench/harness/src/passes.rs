//! The pass loop of `bench run`: N full passes over the case × runner
//! matrix, each pass in a fresh shuffled order, each pass bracketed by
//! a calibration reading.
//!
//! Interleaving passes samples the machine's drift across time rather
//! than N back-to-back runs of one cell; shuffling the order inside a
//! pass keeps a slow drift from landing on the same cells every pass;
//! the calibration binary, run between every two cells, says whether
//! the machine moved under a cell (`machine_probe`).

use std::path::Path;
use std::time::Duration;

use anyhow::Result;

use crate::bench::{self, CacheRejected, RunOutcome};
use crate::case::Case;
use crate::machine_probe::{CELL_REDOS, Probe, REDO_PAUSE, Reading, busy_snapshot, is_clean};
use crate::report::Calibration;
use crate::runner::Runner;

/// A pass whose calibration readings differ by more than this ran on
/// a machine that changed under it.
const CALIBRATION_DRIFT_PCT: f64 = 3.0;

/// xorshift64*: enough to derandomise an order, and no dependency.
struct Shuffle(u64);

impl Shuffle {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn order(&mut self, n: usize) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let j = (self.next() % (i as u64 + 1)) as usize;
            idx.swap(i, j);
        }
        idx
    }
}

pub struct Passes<'a> {
    pub cases: &'a [Case],
    pub runners: &'a [Runner],
    pub runs: usize,
    pub work_dir: &'a Path,
    pub workspace: &'a Path,
    pub seed: u64,
    /// Run command of the compiled calibration binary, args included;
    /// `None` skips calibration.
    pub calibration_bin: Option<String>,
    pub cache: Option<&'a crate::artifact_cache::Checked<'a>>,
}

/// Compiles the calibration program with the `c` runner's own compile
/// template and returns its run command, `args` appended. `None` when
/// the compiler is not there — the run goes on without calibration
/// rather than not at all.
pub fn build_calibration(
    c: &Runner,
    src: &Path,
    args: &[String],
    work_dir: &Path,
) -> Result<Option<String>> {
    let Some(template) = &c.compile else {
        return Ok(None);
    };
    let out = work_dir.join(bench::out_name("calibration", "c"));
    let ctx = crate::runner::TemplateContext {
        src: src.to_string_lossy().to_string(),
        out: out.to_string_lossy().to_string(),
        case: "calibration".to_string(),
        workspace: String::new(),
    };
    let cmd = ctx.substitute(template);
    let parts = crate::runner::split_cmd(&cmd);
    let compile_args: Vec<&str> = parts[1..].iter().map(String::as_str).collect();
    match crate::exec::spawn_output_bounded(&parts[0], &compile_args, &[], Duration::from_secs(120))
    {
        Ok(o) if o.status.success() => {
            let mut run = out.to_string_lossy().to_string();
            for a in args {
                run.push(' ');
                run.push_str(a);
            }
            Ok(Some(run))
        }
        _ => Ok(None),
    }
}

impl Passes<'_> {
    /// Runs every pass and returns one aggregated outcome per cell, in
    /// case-major order, plus each pass's machine record. A cell runs
    /// again while a probe next to it reads the machine as busy
    /// (`machine_probe`); the record says which cells did and whether
    /// any stayed bracketed by a busy probe.
    pub fn run(&self) -> Result<(Vec<RunOutcome>, Vec<Calibration>)> {
        let nr = self.runners.len();
        let ncell = self.cases.len() * nr;
        let mut acc: Vec<Vec<RunOutcome>> = (0..ncell).map(|_| Vec::new()).collect();
        // compile_ms does not change across passes for the same (case,
        // runner), so passes 2+ reuse the first accepted one; which
        // runners also reuse pass 1's artifact is up to `run_one`.
        let mut compile_cache: Vec<Option<f64>> = vec![None; ncell];
        let mut probe = match &self.calibration_bin {
            Some(b) => Some(Probe::new(b.clone())?),
            None => {
                eprintln!(
                    "→ no calibration binary (c runner or its compiler missing); passes run unprobed"
                );
                None
            }
        };
        // every accepted cell's two bracketing probes, judged again at the
        // end against the run's final floor
        let mut brackets: Vec<Vec<(String, f64, f64)>> = Vec::new();
        let mut calibration = Vec::new();
        let mut shuffle = Shuffle(self.seed | 1);
        for pass in 1..=self.runs {
            let mut rec = PassRecord::new(pass);
            let mut before = match probe.as_mut() {
                Some(p) => Some(rec.note(p.read()?)),
                None => None,
            };
            let mut pass_brackets = Vec::new();
            for idx in shuffle.order(ncell) {
                let (ci, ri) = (idx / nr, idx % nr);
                let (c, r) = (&self.cases[ci], &self.runners[ri]);
                let label = format!("{} × {}", c.name, r.name);
                if self.runs > 1 {
                    eprintln!("→ {label} (pass {pass}/{})", self.runs);
                } else {
                    eprintln!("→ {label}");
                }
                let mut tries = 0;
                let mut rejected = None;
                let outcome = loop {
                    let mut outcome = bench::run_one(
                        c,
                        r,
                        self.work_dir,
                        self.workspace,
                        compile_cache[idx],
                        pass,
                        self.cache,
                    )?;
                    keep_rejection(&mut rejected, &mut outcome);
                    let (Some(p), Some(pre)) = (probe.as_mut(), before) else {
                        break outcome;
                    };
                    let post = rec.note(p.read()?);
                    before = Some(post);
                    if p.is_clean(&pre) && p.is_clean(&post) {
                        pass_brackets.push((label.clone(), pre.ms, post.ms));
                        break outcome;
                    }
                    busy_snapshot(&label);
                    if tries == CELL_REDOS {
                        // a contaminated pass fails the run whatever the other cells
                        // read, so the rest of the run would be time spent for nothing
                        anyhow::bail!(
                            "CONTAMINATED: {label}: still bracketed by a busy probe after \
                             {tries} redos ({:.3} / {:.3} ms, floor {:.3}); pass {pass} is \
                             contaminated, the run ends here",
                            pre.ms,
                            post.ms,
                            p.floor_ms()
                        );
                    }
                    tries += 1;
                    eprintln!(
                        "⚠ {label}: probe {:.3} / {:.3} ms against floor {:.3}; again in {} s",
                        pre.ms,
                        post.ms,
                        p.floor_ms(),
                        REDO_PAUSE.as_secs()
                    );
                    if !rec.redone.contains(&label) {
                        rec.redone.push(label.clone());
                    }
                    std::thread::sleep(REDO_PAUSE);
                    before = Some(rec.note(p.read_after_pause()?));
                };
                if compile_cache[idx].is_none() {
                    compile_cache[idx] = outcome.compile_ms;
                }
                acc[idx].push(outcome);
            }
            brackets.push(pass_brackets);
            if probe.is_some() {
                calibration.push(rec);
            }
        }
        let calibration = match &probe {
            Some(p) => finish(calibration, &brackets, p.floor_ms()),
            None => Vec::new(),
        };
        let mut rows = Vec::with_capacity(ncell);
        for passes in acc {
            rows.push(if passes.len() > 1 {
                crate::report::aggregate(passes)
            } else {
                passes.into_iter().next().expect("at least one pass")
            });
        }
        Ok((rows, calibration))
    }
}

/// A redo after a rejected hit finds the entry the first try stored; the
/// row still records the first try's rejection.
fn keep_rejection(earlier: &mut Option<CacheRejected>, outcome: &mut RunOutcome) {
    if earlier.is_none() {
        *earlier = outcome.cache_rejected.take();
    }
    outcome.cache_rejected = earlier.clone();
}

/// One pass's probe readings as they come.
struct PassRecord {
    pass: usize,
    readings: Vec<Reading>,
    redone: Vec<String>,
    dirty: Vec<String>,
}

impl PassRecord {
    fn new(pass: usize) -> Self {
        Self {
            pass,
            readings: Vec::new(),
            redone: Vec::new(),
            dirty: Vec::new(),
        }
    }

    fn note(&mut self, r: Reading) -> Reading {
        self.readings.push(r);
        r
    }
}

/// Judges every accepted cell's brackets again against the final floor:
/// a floor that fell after a cell was accepted can turn its probes busy.
fn finish(
    recs: Vec<PassRecord>,
    brackets: &[Vec<(String, f64, f64)>],
    floor_ms: f64,
) -> Vec<Calibration> {
    recs.into_iter()
        .zip(brackets)
        .map(|(mut rec, br)| {
            for (label, pre, post) in br {
                if !(is_clean(*pre, floor_ms) && is_clean(*post, floor_ms)) {
                    // no process list exists for these: the probes were clean when read
                    eprintln!(
                        "⚠ {label}: probe {pre:.3} / {post:.3} ms is busy against the final floor \
                         {floor_ms:.3}; pass {} is contaminated",
                        rec.pass
                    );
                    rec.dirty.push(label.clone());
                }
            }
            let first = rec.readings.first().copied();
            let last = rec.readings.last().copied();
            let ms: Vec<f64> = rec.readings.iter().map(|r| r.ms).collect();
            let loads: Vec<f64> = rec.readings.iter().filter_map(|r| r.load1).collect();
            let start_ms = first.map_or(0.0, |r| r.ms);
            let end_ms = last.map_or(0.0, |r| r.ms);
            Calibration {
                pass: rec.pass,
                start_ms,
                end_ms,
                start_instructions: first.and_then(|r| r.instructions),
                end_instructions: last.and_then(|r| r.instructions),
                unstable: ((end_ms - start_ms) / start_ms * 100.0).abs() > CALIBRATION_DRIFT_PCT,
                floor_ms,
                probes: ms.len(),
                probe_max_ms: ms.iter().copied().fold(0.0, f64::max),
                probes_busy: ms.iter().filter(|m| !is_clean(**m, floor_ms)).count(),
                load1_start: first.and_then(|r| r.load1),
                load1_max: loads.iter().copied().reduce(f64::max),
                load1_end: last.and_then(|r| r.load1),
                redone_cells: rec.redone,
                contaminated: !rec.dirty.is_empty(),
                dirty_cells: rec.dirty,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shuffle_is_a_permutation_and_seeded() {
        let a = Shuffle(42 | 1).order(46);
        let b = Shuffle(42 | 1).order(46);
        assert_eq!(a, b);
        let mut sorted = a.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..46).collect::<Vec<_>>());
        assert_ne!(Shuffle(44 | 1).order(46), a);
    }

    /// A probe that turns slow once the floor is taken keeps the first cell
    /// bracketed by a busy probe through every redo: the run ends there,
    /// failed, and the second cell never runs.
    #[test]
    fn a_contaminated_pass_ends_the_run() {
        use std::os::unix::fs::PermissionsExt;
        let t = crate::testdir::TempDir::new("contaminated");
        let ran = t.0.join("ran");
        let counter = t.0.join("probes");
        // 5 floor probes and the pass's first probe, three runs each, are fast
        let probe = t.0.join("probe.sh");
        std::fs::write(
            &probe,
            format!(
                "#!/bin/sh\nn=$(cat {c} 2>/dev/null || echo 0); n=$((n + 1)); echo $n > {c}\n\
                 [ \"$n\" -le 18 ] || sleep 0.3\n",
                c = counter.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let cases: Vec<Case> = ["one", "two"]
            .iter()
            .map(|name| {
                let dir = t.0.join(name);
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(
                    dir.join("main.c"),
                    format!("echo hi\necho {name} >> {}\n", ran.display()),
                )
                .unwrap();
                Case {
                    name: (*name).into(),
                    dir,
                    expected_stdout: "hi\n".into(),
                    run_warmup: 0,
                    run_runs: 1,
                    compile_warmup: 0,
                    compile_runs: 1,
                    tolerance: 0,
                    args: Vec::new(),
                }
            })
            .collect();
        let runners = [Runner {
            name: "cp".into(),
            detect: "/bin/echo cp-1.0".into(),
            src_filename: "main.c".into(),
            compile: Some("/bin/cp {src} {out}".into()),
            run: "/bin/sh {out}".into(),
            phases_env: None,
            cache: false,
        }];
        let err = Passes {
            cases: &cases,
            runners: &runners,
            runs: 2,
            work_dir: &t.0,
            workspace: &t.0,
            seed: 7,
            calibration_bin: Some(probe.to_string_lossy().to_string()),
            cache: None,
        }
        .run()
        .expect_err("a contaminated pass fails the run");
        assert!(err.to_string().starts_with("CONTAMINATED: "), "{err}");
        let lines = std::fs::read_to_string(&ran).unwrap();
        let lines: Vec<&str> = lines.lines().collect();
        assert!(!lines.is_empty());
        assert!(lines.iter().all(|l| *l == lines[0]), "{lines:?}");
        // floor + first probe 18, then 1 + CELL_REDOS brackets of two probes:
        // a pause read takes 6 runs, a plain one 3
        let probes: usize = std::fs::read_to_string(&counter)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert_eq!(probes, 18 + 3 + CELL_REDOS * (6 + 3));
    }

    /// The first try rejects an entry whose file changed after the check
    /// and stores a fresh one; the redo takes that one, and the row keeps
    /// the rejection.
    #[test]
    fn a_redo_after_a_rejected_hit_keeps_the_rejection() {
        use crate::artifact_cache::{Cache, CellKey, prepare};
        let t = crate::testdir::TempDir::new("redo-rejected");
        let src = t.0.join("main.c");
        std::fs::write(&src, "#!/bin/sh\necho hi\n").unwrap();
        let c = Case {
            name: "k".into(),
            dir: t.0.clone(),
            expected_stdout: "hi\n".into(),
            run_warmup: 0,
            run_runs: 1,
            compile_warmup: 0,
            compile_runs: 1,
            tolerance: 0,
            args: Vec::new(),
        };
        let r = Runner {
            name: "cp".into(),
            detect: "/bin/echo cp-1.0".into(),
            src_filename: "main.c".into(),
            compile: Some("/bin/cp {src} {out}".into()),
            run: "/bin/sh {out}".into(),
            phases_env: None,
            cache: true,
        };
        let cache = Cache::new(t.0.join("cache"));
        let key = CellKey::of(&r, &c, &src, &t.0, "cp-1.0").unwrap();
        cache.store("k × cp", &key, &src, 4.0).unwrap();
        let (ch, mut rec) = prepare(
            &cache,
            std::slice::from_ref(&c),
            std::slice::from_ref(&r),
            &t.0,
            0,
        )
        .unwrap();
        std::fs::write(cache.lookup(&key).unwrap().bin, "altered").unwrap();

        let mut rejected = None;
        let mut tries = Vec::new();
        for _ in 0..2 {
            let mut o = bench::run_one(&c, &r, &t.0, &t.0, None, 1, Some(&ch)).unwrap();
            keep_rejection(&mut rejected, &mut o);
            tries.push(o);
        }
        assert!(!tries[0].cached && tries[0].cache_rejected.is_some());
        assert!(tries[1].cached, "the redo takes the fresh entry");
        assert_eq!(tries[1].cache_rejected, tries[0].cache_rejected);
        rec.count_rows(&tries[1..]);
        assert_eq!((rec.hits, rec.rejected_hits), (0, 1));
    }
}
