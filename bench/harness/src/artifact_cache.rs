//! Comparator artifacts kept across harness runs, keyed by content.
//!
//! A comparator binary (clang / rustc / go / deno compile) is a function
//! of its source, its compiler and its command line. When all three match
//! an entry, the run copies the cached binary and the compile_ms measured
//! when it was built instead of compiling again; the row says `cached`.
//! Only runners marked `cache = true` take part: torajs and bun compile
//! every run.
//!
//! The key trusts that the compiler is deterministic and that nothing
//! outside the key (headers, SDK, environment) moved. Every run checks
//! that before any entry is used: one cached cell, picked from the run's
//! seed, is compiled again, and a digest that differs from the cached one
//! empties the whole cache, so the run goes on cold and no reading in it
//! rests on a cached binary.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::case::Case;
use crate::runner::{Runner, TemplateContext};

/// Cache location under the workspace: inside `target/`, so it survives
/// rsync of the tree (which excludes `target/`) and is never tracked.
pub const DIR: &str = "target/bench-artifact-cache";

/// Hex SHA-256 of a byte string.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut hex = String::with_capacity(64);
    for b in torajs_crypto::sha2::sha256(bytes) {
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

/// The three inputs a cached artifact is a function of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellKey {
    pub src_sha256: String,
    /// First line of the runner's own version command, as run.
    pub version: String,
    /// Compile command line, `{out}` left as written: the output path
    /// changes every run and is checked by the spot check instead.
    pub cmd: String,
}

impl CellKey {
    pub fn digest(&self) -> String {
        sha256_hex(format!("{}\0{}\0{}", self.src_sha256, self.version, self.cmd).as_bytes())
    }

    /// `None` when the runner does not cache or has no compile step.
    pub fn of(
        runner: &Runner,
        case: &Case,
        src: &Path,
        workspace: &Path,
        version: &str,
    ) -> Option<Self> {
        if !runner.cache {
            return None;
        }
        let template = runner.compile.as_ref()?;
        let ctx = TemplateContext {
            src: src.to_string_lossy().to_string(),
            out: "{out}".to_string(),
            case: case.name.clone(),
            workspace: workspace.to_string_lossy().to_string(),
        };
        Some(Self {
            src_sha256: sha256_hex(&std::fs::read(src).ok()?),
            version: version.to_string(),
            cmd: ctx.substitute(template),
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Meta {
    key: CellKey,
    compile_ms: f64,
    sha256: String,
}

pub struct Hit {
    pub bin: PathBuf,
    pub compile_ms: f64,
    pub sha256: String,
}

pub struct Cache {
    dir: PathBuf,
}

impl Cache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where a cached runner's compile writes `{out}`: one fixed path per
    /// cell instead of the run's work dir, because the output path can
    /// reach the binary (rustc with `-C lto=fat` names its object file
    /// after it, and that name lands in the symbol table), and then every
    /// run would build a different artifact.
    pub fn build_path(&self, out_name: &str) -> Result<PathBuf> {
        let dir = self.dir.join("build");
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        Ok(dir.join(out_name))
    }

    fn entry(&self, key: &CellKey) -> PathBuf {
        self.dir.join(key.digest())
    }

    pub fn lookup(&self, key: &CellKey) -> Option<Hit> {
        let entry = self.entry(key);
        let meta: Meta =
            serde_json::from_slice(&std::fs::read(entry.join("meta.json")).ok()?).ok()?;
        let bin = entry.join("artifact");
        (meta.key == *key && bin.is_file()).then_some(Hit {
            bin,
            compile_ms: meta.compile_ms,
            sha256: meta.sha256,
        })
    }

    /// Stores `artifact` under `key`; the entry appears whole or not at
    /// all (written aside, then renamed into place).
    pub fn store(&self, key: &CellKey, artifact: &Path, compile_ms: f64) -> Result<()> {
        let bytes =
            std::fs::read(artifact).with_context(|| format!("reading {}", artifact.display()))?;
        let meta = Meta {
            key: key.clone(),
            compile_ms,
            sha256: sha256_hex(&bytes),
        };
        let entry = self.entry(key);
        let tmp = self
            .dir
            .join(format!(".tmp-{}-{}", std::process::id(), key.digest()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
        std::fs::copy(artifact, tmp.join("artifact"))?;
        std::fs::write(tmp.join("meta.json"), serde_json::to_vec_pretty(&meta)?)?;
        let _ = std::fs::remove_dir_all(&entry);
        std::fs::rename(&tmp, &entry).with_context(|| format!("renaming into {}", entry.display()))
    }

    pub fn clear(&self) -> Result<()> {
        if self.dir.exists() {
            std::fs::remove_dir_all(&self.dir)
                .with_context(|| format!("removing {}", self.dir.display()))?;
        }
        Ok(())
    }
}

/// What the run's cache did, written into the results file.
#[derive(Debug, Serialize)]
pub struct CacheRecord {
    pub dir: String,
    /// Picks the cell the spot check compiles again.
    pub check_seed: u64,
    /// Cells of this run that had an entry before the check.
    pub entries_found: usize,
    pub checked_cell: Option<String>,
    pub check: Check,
    /// Rows of this run built from a cached artifact.
    pub hits: usize,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    /// Nothing cached for this run's cells: nothing to check.
    NoEntry,
    Match,
    /// The rebuilt artifact differs from the cached one (or the rebuild
    /// failed): the cache was emptied before any entry was used.
    MismatchCleared {
        cached: String,
        rebuilt: Option<String>,
    },
}

/// Compiles one cached cell again, picked by `seed`, and empties the cache
/// when the result differs from the entry. Runs before any entry is used.
pub fn spot_check(
    cache: &Cache,
    cases: &[Case],
    runners: &[Runner],
    workspace: &Path,
    seed: u64,
) -> Result<CacheRecord> {
    let mut found = Vec::new();
    for r in runners.iter().filter(|r| r.cache) {
        let Some(version) = r.detect_version(workspace) else {
            continue;
        };
        for c in cases {
            let src = crate::runner::resolve_src(&c.dir, &r.src_filename);
            if let Some(key) = CellKey::of(r, c, &src, workspace, &version)
                && let Some(hit) = cache.lookup(&key)
            {
                found.push((c, r, src, hit));
            }
        }
    }
    let mut record = CacheRecord {
        dir: cache.dir().to_string_lossy().to_string(),
        check_seed: seed,
        entries_found: found.len(),
        checked_cell: None,
        check: Check::NoEntry,
        hits: 0,
    };
    if found.is_empty() {
        return Ok(record);
    }
    let pick = (seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize % found.len();
    let (c, r, src, hit) = &found[pick];
    record.checked_cell = Some(format!("{} × {}", c.name, r.name));
    let out = cache.build_path(&crate::bench::out_name(&c.name, &r.name))?;
    let ctx = TemplateContext {
        src: src.to_string_lossy().to_string(),
        out: out.to_string_lossy().to_string(),
        case: c.name.clone(),
        workspace: workspace.to_string_lossy().to_string(),
    };
    let template = r.compile.as_ref().expect("a cached runner compiles");
    let rebuilt = crate::bench::compile_once(&ctx.substitute(template))
        .then(|| std::fs::read(&out).ok().map(|b| sha256_hex(&b)))
        .flatten();
    if rebuilt.as_deref() == Some(hit.sha256.as_str()) {
        record.check = Check::Match;
    } else {
        cache.clear()?;
        record.check = Check::MismatchCleared {
            cached: hit.sha256.clone(),
            rebuilt,
        };
    }
    Ok(record)
}

#[cfg(test)]
mod tests;
