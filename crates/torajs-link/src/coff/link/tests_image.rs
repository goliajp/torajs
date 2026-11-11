//! A link that reads the runtime image of its `.lib` files writes the
//! same executable, byte for byte, as one that reads the files.

use torajs_pe::{
    IMAGE_SCN_CNT_CODE, IMAGE_SCN_CNT_INITIALIZED_DATA, IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_READ,
    IMAGE_SCN_MEM_WRITE, IMAGE_SYM_CLASS_EXTERNAL,
};
use torajs_rtimage::archive::ArMember;
use torajs_rtimage::image::{ImageError, build_from_members};
use torajs_rtimage::member_name::MemberName;

use super::*;
use crate::coff::read::image::build_pe_image;
use crate::coff::read::tests::{Sec, object, sym};

const A: &[u8] = include_bytes!("testdata/pe_link_a.obj");
const B: &[u8] = include_bytes!("testdata/pe_link_b.obj");
const KERNEL32: &[u8] = include_bytes!("testdata/kernel32.lib");
const MIXED: &[u8] = include_bytes!("../read/testdata/coff_mixed.lib");

/// The executable linked from `libs` as files and from their image.
fn both_ways(objects: &[(&str, &[u8])], libs: &[&[u8]], entry: &str) -> (Vec<u8>, Vec<u8>) {
    let image = build_pe_image(libs).unwrap();
    let link = |libs| {
        let input = PeLinkInput {
            objects: objects.to_vec(),
            libs,
            entry,
            crt_start: false,
        };
        link_pe(&input).unwrap().write().unwrap()
    };
    (
        link(PeLibs::Archives(libs.to_vec())),
        link(PeLibs::Image(&image)),
    )
}

#[test]
fn the_fixture_links_the_same_from_the_image() {
    let (files, image) = both_ways(&[("a.obj", A), ("b.obj", B)], &[KERNEL32], "start");
    assert_eq!(files, image);
}

#[test]
fn objects_and_imports_of_two_archives_link_the_same_from_their_image() {
    // what `coff_mixed.lib`'s object leaves to other inputs
    let secs = [
        Sec {
            name: b".text",
            flags: IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ,
            data: vec![0xc3; 16],
            relocs: vec![],
        },
        Sec {
            name: b".data",
            flags: IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ | IMAGE_SCN_MEM_WRITE,
            data: vec![0; 4],
            relocs: vec![],
        },
    ];
    let syms = [
        sym(b"ext_fn", 0, 1, IMAGE_SYM_CLASS_EXTERNAL, 0),
        sym(b"far_away", 0, 2, IMAGE_SYM_CLASS_EXTERNAL, 0),
    ];
    let o = object(&secs, &syms, b"");
    let (files, image) = both_ways(&[("x.obj", &o)], &[MIXED, KERNEL32], "use");
    assert_eq!(files, image);
}

fn link_image(image: &[u8]) -> PeLinkError {
    link_pe(&PeLinkInput {
        objects: vec![("a.obj", A)],
        libs: PeLibs::Image(image),
        entry: "start",
        crt_start: false,
    })
    .unwrap_err()
}

#[test]
fn an_image_that_does_not_parse_is_refused() {
    assert!(matches!(
        link_image(b"nope"),
        PeLinkError::Image(ImageError::Truncated)
    ));
}

#[test]
fn a_bad_short_import_in_the_image_is_named() {
    // version 0 import signatures, `SizeOfData` past the member
    let mut import = vec![0, 0, 0xff, 0xff, 0, 0, 0x64, 0x86, 0, 0, 0, 0];
    import.extend_from_slice(&100u32.to_le_bytes());
    import.extend_from_slice(&[0; 4]);
    let bad = ArMember {
        name: MemberName::new("bad.dll"),
        data: &import,
    };
    let image = build_from_members(&[vec![], vec![bad]]).unwrap();
    match link_image(&image) {
        PeLinkError::Import { input, member, .. } => {
            assert_eq!((input, member.as_str()), (2, "bad.dll"));
        }
        e => panic!("{e:?}"),
    }
}
