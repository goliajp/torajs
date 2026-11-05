//! A runner's version, read again before every cell without running its
//! version command every time.
//!
//! A comparator can upgrade while a run is under way (bun, rustc, go and
//! deno update themselves), and a row must carry the version that built
//! it. The version command costs a process spawn, so its answer is kept
//! with the identity of the binary it describes (canonical path, device,
//! inode, size, mtime) and asked again only when that identity moves. A
//! runner whose binary cannot be located is asked every time.
//!
//! A version manager's shim (mise, asdf, volta) stays the same file when
//! the tool behind it upgrades, so through a shim an upgrade is not seen.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::runner::{Runner, split_cmd};

/// Identity of a binary as the file system reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    path: PathBuf,
    dev: u64,
    ino: u64,
    size: u64,
    mtime: (i64, i64),
}

impl Stamp {
    fn of(path: &Path) -> Option<Self> {
        let path = std::fs::canonicalize(path).ok()?;
        let m = std::fs::metadata(&path).ok()?;
        Some(Self {
            dev: m.dev(),
            ino: m.ino(),
            size: m.size(),
            mtime: (m.mtime(), m.mtime_nsec()),
            path,
        })
    }
}

#[derive(Default)]
pub struct VersionProbe {
    seen: RefCell<HashMap<String, (Stamp, String)>>,
}

impl VersionProbe {
    /// The runner's version as of now; `None` when its version command
    /// fails. A failure is not kept: the next call asks again.
    pub fn detect(&self, runner: &Runner, workspace: &Path) -> Option<String> {
        // the stamp is taken first: a binary replaced while the command
        // runs leaves an old stamp, and the next call asks again
        let stamp = binary_of(runner, workspace).and_then(|p| Stamp::of(&p));
        if let Some(s) = &stamp
            && let Some((seen, v)) = self.seen.borrow().get(&runner.name)
            && seen == s
        {
            return Some(v.clone());
        }
        let version = runner.detect_version(workspace)?;
        if let Some(s) = stamp {
            self.seen
                .borrow_mut()
                .insert(runner.name.clone(), (s, version.clone()));
        }
        Some(version)
    }
}

/// The binary the runner's version command describes.
fn binary_of(runner: &Runner, workspace: &Path) -> Option<PathBuf> {
    let cmd = runner
        .detect
        .replace("{workspace}", &workspace.to_string_lossy());
    let rustup_home = std::env::var_os("RUSTUP_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".rustup")));
    resolve(
        &split_cmd(&cmd),
        std::env::var_os("PATH").as_deref(),
        rustup_home.as_deref(),
    )
}

/// `rustup run <toolchain> <tool> …` describes the toolchain's tool, not
/// the rustup binary, which stays put when the toolchain updates; any
/// other command describes its own program, looked up in `path` when it
/// names no directory.
fn resolve(parts: &[String], path: Option<&OsStr>, rustup_home: Option<&Path>) -> Option<PathBuf> {
    let program = lookup(parts.first()?, path)?;
    if program.file_name()? != "rustup" {
        return Some(program);
    }
    let [_, run, toolchain, tool, ..] = parts else {
        return None;
    };
    if run != "run" {
        return None;
    }
    // `stable` is installed as `stable-<host triple>`
    let prefix = format!("{toolchain}-");
    let dirs: Vec<PathBuf> = std::fs::read_dir(rustup_home?.join("toolchains"))
        .ok()?
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            *name == **toolchain || name.starts_with(&prefix)
        })
        .map(|e| e.path())
        .collect();
    match dirs.as_slice() {
        [one] => Some(one.join("bin").join(tool)).filter(|p| p.is_file()),
        _ => None,
    }
}

/// The program as execvp finds it: a name with a slash is taken as is,
/// a bare name is the first executable file of that name on `path`.
pub(crate) fn lookup(program: &str, path: Option<&OsStr>) -> Option<PathBuf> {
    if program.contains('/') {
        return Some(PathBuf::from(program));
    }
    std::env::split_paths(path?)
        .map(|d| d.join(program))
        .find(|p| is_executable_file(p))
}

fn is_executable_file(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests;
