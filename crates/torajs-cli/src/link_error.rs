//! What `tr build` prints when the link fails. A name left unresolved
//! that carries an optional runtime library's symbol prefix, and that no
//! overlay of the target's image defines, means this target has no copy
//! of that library: the feature it implements is reported as not
//! implemented for the target yet, instead of as a bare symbol name.

use std::fmt::Debug;
use std::process::ExitCode;

use torajs_link::coff::link::PeLinkError;
use torajs_link::elf::link::ElfLinkError;
use torajs_link::{ArchiveLayoutError, ArchiveLinkError, overlay_defining};
use torajs_runtime_image::OPTIONAL_FEATURES;

/// A link failure that may be names nothing defines.
pub(crate) trait UnresolvedNames: Debug + Sized {
    /// The names left unresolved; `None` for any other failure.
    fn unresolved_names(&self) -> Option<&[String]>;
    /// The failure of the same kind leaving just `names` unresolved.
    fn unresolved(names: Vec<String>) -> Self;
}

impl UnresolvedNames for ArchiveLayoutError {
    fn unresolved_names(&self) -> Option<&[String]> {
        match self {
            ArchiveLayoutError::Link(ArchiveLinkError::UnresolvedExterns { names }) => Some(names),
            _ => None,
        }
    }

    fn unresolved(names: Vec<String>) -> Self {
        ArchiveLayoutError::Link(ArchiveLinkError::UnresolvedExterns { names })
    }
}

impl UnresolvedNames for ElfLinkError {
    fn unresolved_names(&self) -> Option<&[String]> {
        match self {
            ElfLinkError::Unresolved(names) => Some(names),
            _ => None,
        }
    }

    fn unresolved(names: Vec<String>) -> Self {
        ElfLinkError::Unresolved(names)
    }
}

impl UnresolvedNames for PeLinkError {
    fn unresolved_names(&self) -> Option<&[String]> {
        match self {
            PeLinkError::Unresolved(names) => Some(names),
            _ => None,
        }
    }

    fn unresolved(names: Vec<String>) -> Self {
        PeLinkError::Unresolved(names)
    }
}

/// Print [`judge`]'s lines to stderr and exit with its code.
pub(crate) fn report<E: UnresolvedNames>(
    triple: &str,
    symbol_prefix: &str,
    overlays: &[&[u8]],
    err: &E,
) -> ExitCode {
    let (lines, code) = judge(triple, symbol_prefix, overlays, err);
    for line in lines {
        eprintln!("{line}");
    }
    ExitCode::from(code)
}

/// The lines `tr build` prints for `err`, a failed link for `triple`
/// whose format spells a C symbol with `symbol_prefix` in front, and the
/// exit code. One line per feature missing, in `OPTIONAL_FEATURES`
/// order, exit 2; any other name left unresolved goes on a `link error`
/// line after them, exit 1. Without a missing feature the one line is
/// the error as it is.
pub(crate) fn judge<E: UnresolvedNames>(
    triple: &str,
    symbol_prefix: &str,
    overlays: &[&[u8]],
    err: &E,
) -> (Vec<String>, u8) {
    let as_is = || (vec![format!("link error: {err:?}")], 1);
    let Some(names) = err.unresolved_names() else {
        return as_is();
    };
    let mut missing = vec![false; OPTIONAL_FEATURES.len()];
    let mut rest = Vec::new();
    for name in names {
        match feature_row(name, symbol_prefix, overlays) {
            Some(row) => missing[row] = true,
            None => rest.push(name.clone()),
        }
    }
    let mut lines: Vec<String> = (OPTIONAL_FEATURES.iter().zip(&missing))
        .filter(|(_, m)| **m)
        .map(|((_, feature), _)| {
            format!("error: {feature} is not implemented for target `{triple}` yet")
        })
        .collect();
    if lines.is_empty() {
        return as_is();
    }
    if rest.is_empty() {
        return (lines, 2);
    }
    lines.push(format!("link error: {:?}", E::unresolved(rest)));
    (lines, 1)
}

/// The `OPTIONAL_FEATURES` row whose library would define `name`, when
/// no overlay of the target's image does.
fn feature_row(name: &str, symbol_prefix: &str, overlays: &[&[u8]]) -> Option<usize> {
    let c_name = name.strip_prefix(symbol_prefix)?;
    let row = (OPTIONAL_FEATURES.iter()).position(|(prefix, _)| c_name.starts_with(prefix))?;
    overlay_defining(overlays, &[name.to_owned()])
        .is_none()
        .then_some(row)
}
