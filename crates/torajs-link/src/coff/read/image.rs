//! The runtime image of a PE target: the `.lib` archives' members in
//! link search order, in the container `torajs_rtimage` stores and a
//! link reads back member by member. Every object and every short
//! import is kept as the archive holds it; a link classifies each
//! member again ([`CoffArMember::classify`]) and reads each object's
//! own symbol table, so the image carries no index rows. The linker
//! members and the long names member are left out: a link reads
//! neither.

use torajs_rtimage::archive::ArMember;
use torajs_rtimage::image::BuildError;

use super::archive::{CoffArError, CoffArMember, parse_coff_archive};

#[derive(Debug)]
pub enum PeImageBuildError {
    Archive {
        archive_idx: usize,
        err: CoffArError,
    },
    Image(BuildError),
}

/// Build the image of `archives` (link search order).
pub fn build_pe_image(archives: &[&[u8]]) -> Result<Vec<u8>, PeImageBuildError> {
    let parsed = archives
        .iter()
        .enumerate()
        .map(|(archive_idx, bytes)| {
            let ar = parse_coff_archive(bytes)
                .map_err(|err| PeImageBuildError::Archive { archive_idx, err })?;
            Ok(ar.members.iter().map(CoffArMember::raw).collect())
        })
        .collect::<Result<Vec<Vec<ArMember<'_>>>, _>>()?;
    torajs_rtimage::image::build_from_members(&parsed).map_err(PeImageBuildError::Image)
}

#[cfg(test)]
mod tests {
    use torajs_rtimage::image::Image;

    use super::*;

    const LIB: &[u8] = include_bytes!("testdata/coff_mixed.lib");

    #[test]
    fn the_image_holds_every_object_and_import_in_order() {
        let ar = parse_coff_archive(LIB).unwrap();
        let image = build_pe_image(&[LIB, LIB]).unwrap();
        let view = Image::parse(&image).unwrap();
        assert_eq!(view.archive_count(), 2);
        for a in 0..2 {
            let got: Vec<_> = view.members(a).map(|m| (m.name, m.data)).collect();
            let want: Vec<_> = ar
                .members
                .iter()
                .map(|m| (m.raw().name, m.raw().data))
                .collect();
            assert_eq!(got, want);
        }
        let is_import = |m: &CoffArMember<'_>| matches!(m, CoffArMember::Import { .. });
        let kinds: Vec<bool> = view
            .members(0)
            .map(|m| is_import(&CoffArMember::classify(m).unwrap()))
            .collect();
        assert_eq!(kinds, ar.members.iter().map(is_import).collect::<Vec<_>>());
        assert_eq!(kinds.iter().filter(|&&k| k).count(), 3);
        assert_eq!(view.symbol_count(), 0);
    }

    #[test]
    fn an_archive_that_does_not_parse_is_named() {
        match build_pe_image(&[LIB, b"!<arch>\nshort"]).unwrap_err() {
            PeImageBuildError::Archive { archive_idx, .. } => assert_eq!(archive_idx, 1),
            e => panic!("{e:?}"),
        }
    }
}
