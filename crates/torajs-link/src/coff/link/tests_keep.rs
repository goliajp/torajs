//! Which sections a loaded member brings without a relocation naming
//! them, on objects built row by row.

use torajs_pe::{
    AuxSectionDefinition, IMAGE_COMDAT_SELECT_ANY, IMAGE_REL_AMD64_ADDR32NB,
    IMAGE_REL_AMD64_ADDR64, IMAGE_REL_AMD64_REL32, IMAGE_SCN_ALIGN_4BYTES, IMAGE_SCN_CNT_CODE,
    IMAGE_SCN_CNT_INITIALIZED_DATA, IMAGE_SCN_LNK_COMDAT, IMAGE_SCN_MEM_EXECUTE,
    IMAGE_SCN_MEM_READ, IMAGE_SYM_CLASS_EXTERNAL, IMAGE_SYM_CLASS_STATIC,
};

use super::*;
use crate::coff::read::tests::{Sec, object, sym};

const CODE: u32 = IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ;
const RDATA: u32 = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ;

fn sec(name: &'static [u8], flags: u32, len: usize, relocs: Vec<(u32, u32, u16)>) -> Sec<'static> {
    Sec {
        name,
        flags,
        data: vec![0; len],
        relocs,
    }
}

/// One `RUNTIME_FUNCTION` covering the 16 bytes of the section of row
/// 0.
fn pdata() -> Sec<'static> {
    let nb = IMAGE_REL_AMD64_ADDR32NB;
    let flags = RDATA | IMAGE_SCN_ALIGN_4BYTES;
    let mut s = sec(
        b".pdata",
        flags,
        12,
        vec![(0, 0, nb), (4, 0, nb), (8, 0, nb)],
    );
    s.data[4] = 16;
    s
}

/// A `.lib` of `members`, without linker members.
pub(super) fn lib(members: &[&[u8]]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    for (i, m) in members.iter().enumerate() {
        let name = format!("m{i}.obj/");
        let header = format!(
            "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            0,
            0,
            0,
            644,
            m.len()
        );
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(m);
        if m.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    out
}

/// A `.lib` member defining `name` in its own non-COMDAT code, with
/// that code's `.pdata`.
fn member_with_pdata(name: &[u8]) -> Vec<u8> {
    let syms = [
        sym(b".text", 0, 1, IMAGE_SYM_CLASS_STATIC, 0),
        sym(name, 0, 1, IMAGE_SYM_CLASS_EXTERNAL, 0),
    ];
    object(&[sec(b".text", CODE, 16, vec![]), pdata()], &syms, b"")
}

fn sizes(out: &PeLinked) -> Vec<(&'static str, u32)> {
    let s = &out.layout.shape.sections;
    s.iter().map(|s| (s.name, s.virtual_size)).collect()
}

#[test]
fn a_loaded_member_brings_its_non_comdat_sections_and_drops_unreached_comdats() {
    let def = AuxSectionDefinition {
        length: 16,
        number_of_relocations: 0,
        number_of_linenumbers: 0,
        check_sum: 0,
        number: 0,
        selection: IMAGE_COMDAT_SELECT_ANY,
    };
    // `start` calls `helper` from the first member; nothing names the
    // object's `.pdata`, its `.CRT$XCU` entry or the COMDAT `unused`
    let syms = [
        sym(b".text", 0, 1, IMAGE_SYM_CLASS_STATIC, 0),
        sym(b"start", 0, 1, IMAGE_SYM_CLASS_EXTERNAL, 0),
        sym(b".text$u", 0, 4, IMAGE_SYM_CLASS_STATIC, 1),
        def.to_bytes(),
        sym(b"unused", 0, 4, IMAGE_SYM_CLASS_EXTERNAL, 0),
        sym(b"helper", 0, 0, IMAGE_SYM_CLASS_EXTERNAL, 0),
    ];
    let secs = [
        sec(b".text", CODE, 16, vec![(1, 5, IMAGE_REL_AMD64_REL32)]),
        pdata(),
        sec(b".CRT$XCU", RDATA, 8, vec![(0, 0, IMAGE_REL_AMD64_ADDR64)]),
        sec(b".text$u", CODE | IMAGE_SCN_LNK_COMDAT, 16, vec![]),
    ];
    let o = object(&secs, &syms, b"");
    let (used, unused) = (member_with_pdata(b"helper"), member_with_pdata(b"spare"));
    let archive = lib(&[&used, &unused]);
    let out = link_pe(&PeLinkInput {
        objects: vec![("o.obj", &o)],
        libs: PeLibs::Archives(vec![&archive]),
        entry: "start",
        crt_start: false,
    })
    .unwrap();
    // the object's and `helper`'s code and `.pdata`; not `unused`, not
    // the member defining `spare`
    assert_eq!(sizes(&out), [(".text", 32), (".rdata", 8), (".pdata", 24)]);
    let text = out.layout.section_va(0).unwrap();
    assert_eq!(out.sections[1], text.to_le_bytes());
}
