//! Putting an artifact at `{out}` as a new file.

use anyhow::{Context, Result};
use std::path::Path;

pub(super) fn read_with_mode(path: &Path) -> std::io::Result<(Vec<u8>, u32)> {
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;
    let mut f = std::fs::File::open(path)?;
    let mode = f.metadata()?.permissions().mode();
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    Ok((bytes, mode))
}

/// `to` is unlinked first: when a busy probe redoes a cell, `to` is the
/// binary that just ran, and writing into it rewrites that same vnode
/// (O_TRUNC), so the kernel's cached code signature no longer matches the
/// bytes and the next exec is SIGKILLed.
fn unlink(to: &Path) -> Result<()> {
    match std::fs::remove_file(to) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("removing {}", to.display())),
    }
}

/// Puts a new copy of `from` at `to`.
pub(crate) fn replace_with_copy(from: &Path, to: &Path) -> Result<()> {
    unlink(to)?;
    std::fs::copy(from, to)
        .with_context(|| format!("copying {} to {}", from.display(), to.display()))?;
    Ok(())
}

/// Puts a new file holding `bytes` with permission bits `mode` at `to`.
pub(super) fn replace_with_bytes(bytes: &[u8], mode: u32, to: &Path) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    unlink(to)?;
    let write = || -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(to)?;
        f.write_all(bytes)?;
        // the mode given at open passes through the umask; a copy keeps it whole
        f.set_permissions(std::fs::Permissions::from_mode(mode))
    };
    write().with_context(|| format!("writing {}", to.display()))
}
