//! The merged view of a runtime image with one of its overlays
//! (`torajs_rtimage::image::Overlay`): the archives, symbol index and
//! member tables of the whole image the overlay was built from, each
//! member body read from the default image or the overlay.

use torajs_rtimage::image::{Image, parse_overlay};

use crate::archives_merge::{ArchiveMergeError, MergedArchives};

/// [`crate::archives_merge::merge_archive_indexes`] of the whole image
/// `overlay` describes over `default`, without assembling it.
pub fn merge_overlay<'a>(
    default: &'a [u8],
    overlay: &'a [u8],
) -> Result<MergedArchives<'a>, ArchiveMergeError> {
    let base = Image::parse(default).map_err(ArchiveMergeError::Image)?;
    let over = parse_overlay(overlay).map_err(ArchiveMergeError::Image)?;
    let image = over.index();
    let members = (0..image.archive_count())
        .map(|a| over.members_over(base, a).collect())
        .collect();
    Ok(MergedArchives {
        image,
        members,
        objs: Default::default(),
    })
}
