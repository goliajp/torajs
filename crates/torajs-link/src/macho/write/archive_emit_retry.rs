//! A second link against an overlay of the runtime image
//! (`torajs_rtimage::image::Overlay`): a runtime library only some
//! programs call lives in an overlay, not in the default image, and a
//! program reaches it by referencing its names. The link against the
//! default image names what it could not resolve; when one overlay
//! defines all of it, the same config links again against that
//! overlay. No other judgment of whether a program uses the library
//! exists, so none can miss a use, and a program that resolves against
//! the default image runs no step of this.

use std::borrow::Cow;

use torajs_rtimage::image::parse_overlay;

use super::archive_emit::{Release, link};
use crate::archive_link::ArchiveLayoutError;
use crate::archives_merge::ArchiveLinkError;
use crate::format::MachO;
use crate::link_config::LinkConfig;

/// [`crate::link_to_exec_for_exit`] that links again against the first
/// of `overlays` (overlays of `cfg.image`, the full set of optional
/// libraries last) defining every name the default image leaves
/// unresolved.
pub fn link_to_exec_for_exit_over(
    cfg: LinkConfig<MachO>,
    overlays: &[&[u8]],
) -> Result<Vec<u8>, ArchiveLayoutError> {
    link(Cow::Owned(cfg), Release::AtExit, &[], overlays).map(|(bytes, _)| bytes)
}

/// The first of `overlays` whose symbol index defines every one of
/// `names`.
pub fn overlay_defining<'o>(overlays: &[&'o [u8]], names: &[String]) -> Option<&'o [u8]> {
    overlays.iter().copied().find(|o| {
        // the overlays are the ones tr embeds, built when tr was
        let ix = parse_overlay(o)
            .expect("an embedded overlay parses")
            .index();
        names.iter().all(|n| ix.find_symbol(n).is_some())
    })
}

/// A link that failed, with its config when the failure is a member
/// closure that ran before the dead-strip pre-pass rewrote the config.
pub(super) struct Failed<'c> {
    pub(super) err: ArchiveLayoutError,
    // boxed: an owned config is large, and only a failure carries it
    cfg: Option<Box<Cow<'c, LinkConfig<MachO>>>>,
}

impl<'c> Failed<'c> {
    pub(super) fn unrewritten(err: ArchiveLayoutError, cfg: Cow<'c, LinkConfig<MachO>>) -> Self {
        Failed {
            err,
            cfg: Some(Box::new(cfg)),
        }
    }
}

impl From<ArchiveLayoutError> for Failed<'_> {
    fn from(err: ArchiveLayoutError) -> Self {
        Failed { err, cfg: None }
    }
}

/// The config to link again and the overlay to link it against, or
/// the error the link reports: a closure that failed after the config
/// was rewritten walked the same functions as an earlier closure that
/// succeeded, so it is not where an optional library is first missed.
/// Without an overlay to link against, the names reported are those
/// no overlay defines, when there are any.
pub(super) fn retry_against<'c, 'o>(
    failed: Failed<'c>,
    overlays: &[&'o [u8]],
) -> Result<(Cow<'c, LinkConfig<MachO>>, &'o [u8]), ArchiveLayoutError> {
    let Failed { err, cfg } = failed;
    let Some(cfg) = cfg else {
        return Err(err);
    };
    let ArchiveLayoutError::Link(ArchiveLinkError::UnresolvedExterns { names }) = &err else {
        return Err(err);
    };
    if overlays.is_empty() {
        return Err(err);
    }
    if let Some(overlay) = overlay_defining(overlays, names) {
        return Ok((*cfg, overlay));
    }
    let missing: Vec<String> = names
        .iter()
        .filter(|n| overlay_defining(overlays, std::slice::from_ref(n)).is_none())
        .cloned()
        .collect();
    if missing.is_empty() {
        return Err(err);
    }
    Err(ArchiveLayoutError::Link(
        ArchiveLinkError::UnresolvedExterns { names: missing },
    ))
}
