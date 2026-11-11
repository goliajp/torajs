//! Two `.lib` archives that each carry rustc's allocator shim, the
//! second also the one name the first leaves out: the second's copy
//! loses to the first's, and the same two members in one archive are
//! still refused.

use torajs_pe::{
    AuxSectionDefinition, CoffSymbol, IMAGE_COMDAT_SELECT_NODUPLICATES, IMAGE_REL_AMD64_REL32,
    IMAGE_SCN_CNT_CODE, IMAGE_SCN_LNK_COMDAT, IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_READ,
    IMAGE_SYM_CLASS_EXTERNAL, IMAGE_SYM_CLASS_STATIC,
};

use super::tests_keep::lib;
use super::*;
use crate::coff::read::tests::{Sec, object, sym};

const CODE: u32 = IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ;

const ALLOC: &[u8] = b"_RNvCs6nthM1ZOuvb_7___rustc12___rust_alloc";
const UNSTABLE: &[u8] = b"_RNvCs6nthM1ZOuvb_7___rustc35___rust_no_alloc_shim_is_unstable_v2";

/// A string table of `names`, each with the row name field that
/// points at it.
fn strings(names: &[&[u8]]) -> (Vec<u8>, Vec<[u8; 8]>) {
    let mut table = Vec::new();
    let mut fields = Vec::new();
    for n in names {
        fields.push(CoffSymbol::long_name(4 + table.len() as u32));
        table.extend_from_slice(n);
        table.push(0);
    }
    (table, fields)
}

fn row(name: [u8; 8], section: i16) -> [u8; 18] {
    CoffSymbol {
        name,
        value: 0,
        section_number: section,
        kind: 0,
        storage_class: IMAGE_SYM_CLASS_EXTERNAL,
        number_of_aux_symbols: 0,
    }
    .to_bytes()
}

/// A member defining `shared` in a `NODUPLICATES` COMDAT and, when
/// given, `own` in plain code.
fn member(shared: &[u8], own: Option<&[u8]>) -> Vec<u8> {
    let def = AuxSectionDefinition {
        length: 16,
        number_of_relocations: 0,
        number_of_linenumbers: 0,
        check_sum: 0,
        number: 0,
        selection: IMAGE_COMDAT_SELECT_NODUPLICATES,
    };
    let names: Vec<&[u8]> = [shared].into_iter().chain(own).collect();
    let (table, fields) = strings(&names);
    let mut secs = vec![Sec {
        name: b".text",
        flags: CODE | IMAGE_SCN_LNK_COMDAT,
        data: vec![0; 16],
        relocs: vec![],
    }];
    let mut syms = vec![
        sym(b".text", 0, 1, IMAGE_SYM_CLASS_STATIC, 1),
        def.to_bytes(),
        row(fields[0], 1),
    ];
    if own.is_some() {
        secs.push(Sec {
            name: b".text",
            flags: CODE,
            data: vec![0; 16],
            relocs: vec![],
        });
        syms.push(row(fields[1], 2));
    }
    object(&secs, &syms, &table)
}

/// The program, calling `shared` and `own`, linked against a member
/// defining `shared` and a later one defining both, in two archives or,
/// when not `split`, in one.
fn link(shared: &[u8], own: &[u8], split: bool) -> Result<PeLinked, PeLinkError> {
    let (table, fields) = strings(&[shared, own]);
    let program = object(
        &[Sec {
            name: b".text",
            flags: CODE,
            data: vec![0; 16],
            relocs: vec![(0, 1, IMAGE_REL_AMD64_REL32), (4, 2, IMAGE_REL_AMD64_REL32)],
        }],
        &[
            sym(b"start", 0, 1, IMAGE_SYM_CLASS_EXTERNAL, 0),
            row(fields[0], 0),
            row(fields[1], 0),
        ],
        &table,
    );
    let (first, second) = (member(shared, None), member(shared, Some(own)));
    let libs = if split {
        vec![lib(&[&first]), lib(&[&second])]
    } else {
        vec![lib(&[&first, &second])]
    };
    link_pe(&PeLinkInput {
        objects: vec![("p.obj", &program)],
        libs: PeLibs::Archives(libs.iter().map(Vec::as_slice).collect()),
        entry: "start",
        crt_start: false,
    })
}

#[test]
fn a_later_archives_allocator_shim_loses_to_the_first() {
    let out = link(ALLOC, UNSTABLE, true).unwrap();
    // program 16 bytes, the first archive's shim, then the second
    // member's own code; its shim copy is not placed
    assert_eq!(out.sections[0].len(), 48);
    // the call at 0 reaches the first archive's copy at 16
    assert_eq!(out.sections[0][..4], 12i32.to_le_bytes());
}

#[test]
fn two_copies_in_one_archive_are_refused() {
    let err = link(ALLOC, UNSTABLE, false).unwrap_err();
    assert!(
        matches!(&err, PeLinkError::DuplicateComdat { symbol, selection: 1 }
            if symbol.as_bytes() == ALLOC),
        "{err:?}"
    );
}
