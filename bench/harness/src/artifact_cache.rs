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
//! outside the key (headers, SDK, linker, deployment target, toolchain
//! revision) moved. Those inputs differ per toolchain, so every run checks
//! each caching runner before any entry is used: one of that runner's
//! cached cells, picked from the run's seed, is compiled again, and when
//! the digest differs from the cached one every entry of that runner for
//! the run's cells is removed, so none of that runner's readings rests on
//! a cached binary. The other runners' entries are keyed by their own
//! command lines and stay usable.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::case::Case;
use crate::runner::{Runner, TemplateContext};

mod check;
pub use check::{CacheRecord, Checked, prepare};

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

/// The row label of a cell, `case × runner`.
pub fn cell_name(case: &str, runner: &str) -> String {
    format!("{case} × {runner}")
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
    /// `case × runner`. Entries written before it was recorded lack it;
    /// their cell is recognised by the compile command line instead.
    /// Cells with one key share one entry, and it names only the cell
    /// stored last. When that cell's key moves, eviction removes the entry
    /// though the others still match it; the cost is one compile each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cell: Option<String>,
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

    /// Stores `artifact` under `key` for `cell`; the entry appears whole
    /// or not at all (written aside, then renamed into place).
    pub fn store(&self, cell: &str, key: &CellKey, artifact: &Path, compile_ms: f64) -> Result<()> {
        let bytes =
            std::fs::read(artifact).with_context(|| format!("reading {}", artifact.display()))?;
        let meta = Meta {
            key: key.clone(),
            compile_ms,
            sha256: sha256_hex(&bytes),
            cell: Some(cell.to_string()),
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

    /// Removes the entry under `key`; the bytes it held, 0 when absent.
    pub fn remove(&self, key: &CellKey) -> Result<u64> {
        remove_entry(&self.entry(key))
    }

    /// Every entry directory with its metadata, `None` when that does not
    /// parse.
    fn entries(&self) -> Result<Vec<(PathBuf, Option<Meta>)>> {
        let Ok(dir) = std::fs::read_dir(&self.dir) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for e in dir {
            let path = e?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name.len() != 64 || !name.bytes().all(|b| b.is_ascii_hexdigit()) {
                continue;
            }
            let meta = std::fs::read(path.join("meta.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok());
            out.push((path, meta));
        }
        Ok(out)
    }
}

/// Removes one entry directory; the bytes its files held, 0 when absent.
fn remove_entry(entry: &Path) -> Result<u64> {
    let Ok(files) = std::fs::read_dir(entry) else {
        return Ok(0);
    };
    let mut bytes = 0;
    for f in files {
        bytes += f?.metadata()?.len();
    }
    std::fs::remove_dir_all(entry).with_context(|| format!("removing {}", entry.display()))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests;
