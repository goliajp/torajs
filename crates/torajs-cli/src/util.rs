//! Stateless utility fns extracted from `main.rs` during the
//! file-size known-debt sweep (cli/main.rs 1228 → < 500 LOC). None
//! of these depend on any other module of this crate — they're
//! helpers used across the cmd_* sub-modules.

use std::io::Read;
use std::path::Path;

/// Format a byte count as a human-friendly MB / GB string (used by
/// `tr cache size` reporting).
pub(crate) fn fmt_mb(bytes: u64) -> String {
    let mb = bytes as f64 / 1024.0 / 1024.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{:.0} MB", mb)
    }
}

/// Recursive directory-size sum. Returns 0 on any read failure
/// (cache reports should degrade gracefully on missing / unreadable
/// entries rather than abort the whole subcommand).
pub(crate) fn dir_size_bytes(p: &Path) -> u64 {
    let mut sum: u64 = 0;
    let read = match std::fs::read_dir(p) {
        Ok(r) => r,
        Err(_) => return 0,
    };
    for ent in read.flatten() {
        let meta = match ent.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.is_dir() {
            sum += dir_size_bytes(&ent.path());
        } else {
            sum += meta.len();
        }
    }
    sum
}

/// Hex-encoded nanos-since-epoch suffix for per-build temp dir names.
/// Cheap + unique-enough for the few hundred parallel `tr build`
/// invocations a single host might run (the bench / conformance
/// harness already collision-tests this empirically).
pub(crate) fn rand_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{n:x}")
}

pub(crate) use torajs_unit_build::entry::{
    base_dir_for, dialect_of, print_type_error, print_warning, sloppy_goal_for,
};

/// Read source from a path or `-` for stdin. Mirrors common Unix-CLI
/// convention.
pub(crate) fn read_source(arg: &str) -> Result<String, String> {
    if arg == "-" {
        let mut s = String::new();
        std::io::stdin()
            .read_to_string(&mut s)
            .map_err(|e| format!("reading stdin: {e}"))?;
        Ok(s)
    } else {
        std::fs::read_to_string(arg).map_err(|e| format!("reading {arg}: {e}"))
    }
}

/// Write `bytes` as an executable at `path`. A target that does not
/// exist yet is created directly: a new inode carries no code signature
/// the kernel cached for older bytes, so no rename is needed. That path
/// is not an atomic publish: while it is written, or if the build is
/// killed, the target holds a partial file without the exec mode, which
/// the next write replaces as an existing file. An existing regular file
/// is replaced by `replace_by_rename`. Symlinks are followed, so the
/// link stays and its final target is written. A target that exists but
/// is not a regular file (`/dev/null`, a fifo) is written in place and
/// keeps its mode.
pub(crate) fn write_executable(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::ErrorKind;
    let target = resolve_symlinks(path)?;
    match std::fs::symlink_metadata(&target) {
        Ok(m) if !m.file_type().is_file() => return std::fs::write(&target, bytes),
        Ok(_) => {}
        // a file created between the lstat and the exclusive create takes
        // the rename way without another lstat, as if it had been there
        Err(e) if e.kind() == ErrorKind::NotFound => match create_executable(&target, bytes) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            r => return r,
        },
        Err(e) => return Err(e),
    }
    replace_by_rename(&target, bytes)
}

/// Replace the file at `target` by writing a new file next to it and
/// renaming it over: a copy of the old file the kernel is still running
/// keeps its own inode, and the new file's first exec carries no
/// signature cached for the old bytes. When the directory refuses a new
/// file, the target is rewritten in place, which is only safe while no
/// one is running it.
pub(crate) fn replace_by_rename(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::ErrorKind;
    let name = target
        .file_name()
        .ok_or_else(|| std::io::Error::new(ErrorKind::InvalidInput, "no file name"))?;
    let mut tmp_name = name.to_os_string();
    tmp_name.push(format!(".tr-tmp-{}-{}", std::process::id(), rand_suffix()));
    let tmp = target.with_file_name(tmp_name);
    match create_executable(&tmp, bytes) {
        Ok(()) => {}
        Err(e)
            if matches!(
                e.kind(),
                ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
            ) =>
        {
            return write_in_place(target, bytes);
        }
        Err(e) => return Err(e),
    }
    std::fs::rename(&tmp, target).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Create a new executable at `path`, which must not exist yet; on any
/// failure after the file was created it is removed again.
pub(crate) fn create_executable(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let written = file.write_all(bytes).and_then(|()| set_exec_mode(&file));
    written.inspect_err(|_| {
        let _ = std::fs::remove_file(path);
    })
}

fn write_in_place(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, bytes)?;
    set_exec_mode(&std::fs::File::open(path)?)
}

// fchmod rather than a creation mode: the result is 0755 whatever the umask
fn set_exec_mode(file: &std::fs::File) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o755))?;
    }
    #[cfg(not(unix))]
    let _ = file;
    Ok(())
}

/// Follow `path` through symlinks to the file an open would reach,
/// with the same 40-link limit as the kernel's.
fn resolve_symlinks(path: &Path) -> std::io::Result<std::path::PathBuf> {
    let mut cur = path.to_path_buf();
    for _ in 0..40 {
        match std::fs::symlink_metadata(&cur) {
            Ok(m) if m.file_type().is_symlink() => {
                let next = std::fs::read_link(&cur)?;
                cur = match cur.parent() {
                    Some(dir) if next.is_relative() => dir.join(next),
                    _ => next,
                };
            }
            _ => return Ok(cur),
        }
    }
    Err(std::io::Error::other("too many levels of symbolic links"))
}

/// Tiny utility: convert a byte offset to (line, col) (both 1-based).
/// `(0, 0)` byte offset (the no-source-location sentinel from the
/// Diagnostic substrate) maps to line 1, col 1 — same convention as
/// the LSP's file:1:1 anchor.
pub(crate) fn byte_to_line_col(text: &str, byte: u32) -> (u32, u32) {
    let target = byte as usize;
    let mut line = 1u32;
    let mut col = 1u32;
    for (i, ch) in text.char_indices() {
        if i >= target {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}
