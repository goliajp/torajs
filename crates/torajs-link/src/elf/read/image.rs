//! The runtime image of an ELF target: the archives' members in link
//! search order, in the container `torajs_rtimage` stores and a link
//! reads back member by member. Every member is kept; the link reads
//! each member's own symbol table, so the image carries no index rows.

use torajs_rtimage::image::BuildError;

use crate::elf::read::archive::{GnuArError, parse_gnu_archive};

#[derive(Debug)]
pub enum ElfImageBuildError {
    Archive { archive_idx: usize, err: GnuArError },
    Image(BuildError),
}

/// Build the image of `archives` (link search order).
pub fn build_elf_image(archives: &[&[u8]]) -> Result<Vec<u8>, ElfImageBuildError> {
    let parsed = archives
        .iter()
        .enumerate()
        .map(|(archive_idx, bytes)| {
            parse_gnu_archive(bytes).map_err(|err| ElfImageBuildError::Archive { archive_idx, err })
        })
        .collect::<Result<Vec<_>, _>>()?;
    torajs_rtimage::image::build_from_members(&parsed).map_err(ElfImageBuildError::Image)
}

#[cfg(test)]
mod tests {
    use torajs_rtimage::image::Image;

    use super::*;
    use crate::elf::read::archive::tests::gnu_archive;

    #[test]
    fn the_image_holds_every_member_of_every_archive_in_order() {
        let a = gnu_archive(&[("x.o", b"xx"), ("y.o", b"yyy")]);
        let b = gnu_archive(&[("z.o", b"z")]);
        let image = build_elf_image(&[&a, &b]).unwrap();
        let view = Image::parse(&image).unwrap();
        assert_eq!(view.archive_count(), 2);
        let names: Vec<String> = (0..2)
            .flat_map(|i| view.members(i).map(|m| m.name.to_string()))
            .collect();
        assert_eq!(names, ["x.o", "y.o", "z.o"]);
        assert_eq!(view.member(0, 1).data, b"yyy");
        assert_eq!(view.symbol_count(), 0);
    }

    #[test]
    fn an_archive_that_does_not_parse_is_named() {
        let a = gnu_archive(&[("x.o", b"xx")]);
        match build_elf_image(&[&a, b"!<ar"]).unwrap_err() {
            ElfImageBuildError::Archive { archive_idx, err } => {
                assert_eq!((archive_idx, err), (1, GnuArError::BadMagic));
            }
            e => panic!("{e:?}"),
        }
    }
}
