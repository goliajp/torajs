//! What each run does to the cache before it uses any entry: drop the
//! entries its cells have outgrown, then compile one cached cell of each
//! caching runner again.

use anyhow::Result;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{Cache, CellKey, Hit, cell_name, remove_entry, sha256_hex};
use crate::case::Case;
use crate::runner::{Runner, TemplateContext, resolve_src};
use crate::version_probe::VersionProbe;

/// What the run's cache did, written into the results file.
#[derive(Debug, Serialize)]
pub struct CacheRecord {
    pub dir: String,
    /// Picks the cell the spot check compiles again for each runner.
    pub check_seed: u64,
    /// Entries removed before the check: their cell is one of this run's,
    /// under a key it no longer has (compiler version, source or command
    /// line moved), or their metadata does not parse.
    pub evicted_entries: usize,
    pub evicted_bytes: u64,
    /// Cells of this run that had an entry when the check began.
    pub entries_found: usize,
    /// One per caching runner: those not detected first, then the
    /// checked ones in runner order.
    pub runners: Vec<RunnerCheck>,
    /// Rows of this run built from a cached artifact, none of whose
    /// passes or tries met a rejected one: disjoint from `rejected_hits`.
    pub hits: usize,
    /// Rows whose entry's file, copied, did not have the recorded digest:
    /// the entry was removed and the cell compiled.
    pub rejected_hits: usize,
    /// Rows whose runner had another version than the check keyed it
    /// by: they neither looked an entry up nor stored one.
    pub version_moved: usize,
}

impl CacheRecord {
    /// Counts what the run's rows did with the cache.
    pub fn count_rows(&mut self, rows: &[crate::outcome::RunOutcome]) {
        // a redo after a rejection takes the entry the first try stored;
        // the row counts as rejected only
        self.hits = rows
            .iter()
            .filter(|r| r.cached && r.cache_rejected.is_none())
            .count();
        self.rejected_hits = rows.iter().filter(|r| r.cache_rejected.is_some()).count();
        self.version_moved = rows.iter().filter(|r| r.version_at_check.is_some()).count();
    }
}

#[derive(Debug, PartialEq, Serialize)]
pub struct RunnerCheck {
    pub runner: String,
    /// Cells of this run that had an entry of this runner.
    pub entries_found: usize,
    pub check: Check,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    /// The version command failed: no entry of this runner is looked up
    /// in this run, even if a later detection succeeds.
    NotDetected,
    /// Nothing cached for this runner's cells: nothing to check.
    NoEntry,
    /// The rebuilt artifact of `cell` equals the cached one.
    Match { cell: String },
    /// The rebuilt artifact of `cell`, or the entry's file, differs from
    /// the digest recorded when the entry was stored (or the rebuild
    /// failed): this runner's `cleared` entries for the run's cells were
    /// removed before any was used.
    MismatchCleared {
        cell: String,
        /// Recorded when the entry was stored.
        cached: String,
        /// Of the entry's file as found, `None` when unreadable.
        on_disk: Option<String>,
        rebuilt: Option<String>,
        cleared: usize,
    },
}

/// The cache as a run may use it: only the runners `prepare` checked,
/// and only while each still has the version it detected for them.
pub struct Checked<'a> {
    pub cache: &'a Cache,
    versions: HashMap<String, String>,
    probe: VersionProbe,
}

impl Checked<'_> {
    /// The version `prepare` keyed `runner`'s cells by; `None` when it
    /// did not check that runner.
    pub fn version(&self, runner: &str) -> Option<&str> {
        self.versions.get(runner).map(String::as_str)
    }

    /// `runner`'s version as of now (`VersionProbe`).
    pub fn detect(&self, runner: &Runner, workspace: &Path) -> Option<String> {
        self.probe.detect(runner, workspace)
    }
}

struct Cell<'a> {
    case: &'a Case,
    src: PathBuf,
    key: CellKey,
}

/// Evicts outgrown entries, then spot-checks every caching runner; runs
/// before any entry is used.
///
/// Eviction goes first so that the entries a check can clear are exactly
/// the run's current ones, and so that the disk is freed before the
/// rebuilds write theirs.
pub fn prepare<'a>(
    cache: &'a Cache,
    cases: &[Case],
    runners: &[Runner],
    workspace: &Path,
    seed: u64,
) -> Result<(Checked<'a>, CacheRecord)> {
    let mut per_runner = Vec::new();
    let mut checks = Vec::new();
    let mut versions = HashMap::new();
    let probe = VersionProbe::default();
    for r in runners.iter().filter(|r| r.cache) {
        let Some(version) = probe.detect(r, workspace) else {
            checks.push(RunnerCheck {
                runner: r.name.clone(),
                entries_found: 0,
                check: Check::NotDetected,
            });
            continue;
        };
        per_runner.push((r, cells_of(r, cases, workspace, &version)));
        versions.insert(r.name.clone(), version);
    }
    let (evicted_entries, evicted_bytes) = evict(cache, &per_runner)?;
    for (ri, (r, cells)) in per_runner.iter().enumerate() {
        let pick = seed
            .wrapping_add(ri as u64)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            >> 32;
        checks.push(check_runner(cache, r, cells, workspace, pick as usize)?);
    }
    let record = CacheRecord {
        dir: cache.dir().to_string_lossy().to_string(),
        check_seed: seed,
        evicted_entries,
        evicted_bytes,
        entries_found: checks.iter().map(|c| c.entries_found).sum(),
        runners: checks,
        hits: 0,
        rejected_hits: 0,
        version_moved: 0,
    };
    let checked = Checked {
        cache,
        versions,
        probe,
    };
    Ok((checked, record))
}

/// The cells of `r` that cache, keyed under `version`.
fn cells_of<'c>(r: &Runner, cases: &'c [Case], workspace: &Path, version: &str) -> Vec<Cell<'c>> {
    cases
        .iter()
        .filter_map(|c| {
            let src = resolve_src(&c.dir, &r.src_filename);
            let key = CellKey::of(r, c, &src, workspace, version)?;
            Some(Cell { case: c, src, key })
        })
        .collect()
}

/// Compiles again the cell of `r` that `pick` selects among those with an
/// entry; when the rebuild or the entry's file differs from the recorded
/// digest, removes every entry of `cells`.
fn check_runner(
    cache: &Cache,
    r: &Runner,
    cells: &[Cell],
    workspace: &Path,
    pick: usize,
) -> Result<RunnerCheck> {
    let found: Vec<(&Cell, Hit)> = cells
        .iter()
        .filter_map(|c| cache.lookup(&c.key).map(|h| (c, h)))
        .collect();
    let check = if found.is_empty() {
        Check::NoEntry
    } else {
        let (cell, hit) = &found[pick % found.len()];
        let name = cell_name(&cell.case.name, &r.name);
        let rebuilt = rebuild(cache, cell.case, r, &cell.src, workspace)?;
        // the bytes a hit copies are the entry's file, not its recorded
        // digest, so the file is compared too
        let on_disk = std::fs::read(&hit.bin).ok().map(|b| sha256_hex(&b));
        let want = Some(hit.sha256.as_str());
        if rebuilt.as_deref() == want && on_disk.as_deref() == want {
            Check::Match { cell: name }
        } else {
            for (c, _) in &found {
                cache.remove(&c.key)?;
            }
            Check::MismatchCleared {
                cell: name,
                cached: hit.sha256.clone(),
                on_disk,
                rebuilt,
                cleared: found.len(),
            }
        }
    };
    Ok(RunnerCheck {
        runner: r.name.clone(),
        entries_found: found.len(),
        check,
    })
}

/// Removes every entry whose cell is one of this run's under a key other
/// than the cell's current one; the count and bytes removed. Entries of
/// cells outside the run are kept: a run of one segment, or a filtered
/// run, must not empty what the other segments use. The cache therefore
/// holds at most one entry per cell that runs. An entry whose metadata
/// does not parse belongs to no cell and goes too.
fn evict(cache: &Cache, per_runner: &[(&Runner, Vec<Cell>)]) -> Result<(usize, u64)> {
    let mut current: HashMap<String, &CellKey> = HashMap::new();
    // a command line two cells share names neither: an entry without its
    // cell recorded is then kept, since it cannot be told which it was
    let mut by_cmd: HashMap<&str, Option<String>> = HashMap::new();
    for (r, cells) in per_runner {
        for c in cells {
            let name = cell_name(&c.case.name, &r.name);
            by_cmd
                .entry(&c.key.cmd)
                .and_modify(|n| {
                    if n.as_deref() != Some(name.as_str()) {
                        *n = None;
                    }
                })
                .or_insert_with(|| Some(name.clone()));
            current.insert(name, &c.key);
        }
    }
    let (mut n, mut bytes) = (0, 0);
    for (path, meta) in cache.entries()? {
        // no lookup can ever use an entry whose metadata does not parse
        let Some(meta) = meta else {
            bytes += remove_entry(&path)?;
            n += 1;
            continue;
        };
        let cell = meta
            .cell
            .clone()
            .or_else(|| by_cmd.get(meta.key.cmd.as_str()).cloned().flatten());
        if let Some(key) = cell.and_then(|c| current.get(&c).copied())
            && *key != meta.key
        {
            bytes += remove_entry(&path)?;
            n += 1;
        }
    }
    Ok((n, bytes))
}

/// Compiles `c` with `r` at the cell's fixed build path; the digest of
/// what it wrote, `None` when the compile failed.
fn rebuild(
    cache: &Cache,
    c: &Case,
    r: &Runner,
    src: &Path,
    workspace: &Path,
) -> Result<Option<String>> {
    let out = cache.build_path(&crate::bench::out_name(&c.name, &r.name))?;
    let ctx = TemplateContext {
        src: src.to_string_lossy().to_string(),
        out: out.to_string_lossy().to_string(),
        case: c.name.clone(),
        workspace: workspace.to_string_lossy().to_string(),
    };
    let template = r.compile.as_ref().expect("a cached runner compiles");
    Ok(crate::bench::compile_once(&ctx.substitute(template))
        .then(|| std::fs::read(&out).ok().map(|b| sha256_hex(&b)))
        .flatten())
}
