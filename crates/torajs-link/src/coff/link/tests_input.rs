//! Objects that would send the link out of bounds or round in circles,
//! or that define one name twice, built row by row: each is refused
//! with an error naming what is wrong.

use torajs_pe::{
    AuxSectionDefinition, AuxWeakExternal, IMAGE_COMDAT_SELECT_ANY,
    IMAGE_COMDAT_SELECT_ASSOCIATIVE, IMAGE_REL_AMD64_REL32, IMAGE_SCN_CNT_CODE,
    IMAGE_SCN_LNK_COMDAT, IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_READ, IMAGE_SYM_CLASS_EXTERNAL,
    IMAGE_SYM_CLASS_STATIC, IMAGE_SYM_CLASS_WEAK_EXTERNAL, IMAGE_WEAK_EXTERN_SEARCH_ALIAS,
};

use super::tests_keep::lib;
use super::*;
use crate::coff::read::tests::{Sec, object, sym};

const CODE: u32 = IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ;

/// 16 bytes of code with a `REL32` at 0 to each row of `targets`.
fn text(flags: u32, targets: &[u32]) -> Sec<'static> {
    Sec {
        name: b".text",
        flags,
        data: vec![0; 16],
        relocs: targets
            .iter()
            .map(|&t| (0, t, IMAGE_REL_AMD64_REL32))
            .collect(),
    }
}

/// A weak external `name` and its auxiliary row, defaulting to row
/// `tag`.
fn weak(name: &[u8], tag: u32) -> [[u8; 18]; 2] {
    let aux = AuxWeakExternal {
        tag_index: tag,
        characteristics: IMAGE_WEAK_EXTERN_SEARCH_ALIAS,
    };
    [
        sym(name, 0, 0, IMAGE_SYM_CLASS_WEAK_EXTERNAL, 1),
        aux.to_bytes(),
    ]
}

fn start() -> [u8; 18] {
    sym(b"start", 0, 1, IMAGE_SYM_CLASS_EXTERNAL, 0)
}

fn undefined(name: &[u8]) -> [u8; 18] {
    sym(name, 0, 0, IMAGE_SYM_CLASS_EXTERNAL, 0)
}

fn link(objects: &[&[u8]]) -> Result<PeLinked, PeLinkError> {
    link_pe(&PeLinkInput {
        objects: objects.iter().map(|&o| ("x.obj", o)).collect(),
        libs: PeLibs::Archives(vec![]),
        entry: "start",
        crt_start: false,
    })
}

fn bad_row(err: PeLinkError) -> u32 {
    match err {
        PeLinkError::Member {
            err: CoffMemberError::BadSymbolIndex { index },
            ..
        } => index,
        e => panic!("{e:?}"),
    }
}

#[test]
fn a_relocation_past_the_symbol_table_or_at_an_aux_row_is_refused() {
    let past = object(&[text(CODE, &[7])], &[start()], b"");
    assert_eq!(bad_row(link(&[&past]).unwrap_err()), 7);
    let [w, aux] = weak(b"w", 0);
    let at_aux = object(&[text(CODE, &[2])], &[start(), w, aux], b"");
    assert_eq!(bad_row(link(&[&at_aux]).unwrap_err()), 2);
}

#[test]
fn a_weak_default_past_the_symbol_table_is_refused() {
    let [w, aux] = weak(b"w", 9);
    let o = object(&[text(CODE, &[])], &[start(), w, aux], b"");
    assert_eq!(bad_row(link(&[&o]).unwrap_err()), 9);
}

#[test]
fn an_associative_comdat_of_a_missing_section_is_refused() {
    let def = AuxSectionDefinition {
        length: 16,
        number_of_relocations: 0,
        number_of_linenumbers: 0,
        check_sum: 0,
        number: 5,
        selection: IMAGE_COMDAT_SELECT_ASSOCIATIVE,
    };
    let syms = [
        sym(b".text", 0, 1, IMAGE_SYM_CLASS_STATIC, 1),
        def.to_bytes(),
        start(),
    ];
    let o = object(&[text(CODE | IMAGE_SCN_LNK_COMDAT, &[])], &syms, b"");
    let err = link(&[&o]).unwrap_err();
    assert!(
        matches!(
            err,
            PeLinkError::Member {
                err: CoffMemberError::NoSection { ordinal: 5 },
                ..
            }
        ),
        "{err:?}"
    );
}

#[test]
fn weak_externals_defaulting_to_each_other_are_a_cycle_not_a_loop() {
    // `a` defaults to `b`, which only the second object's weak `b`
    // gives a default, `a` again
    let [a, a_aux] = weak(b"a", 3);
    let first = object(
        &[text(CODE, &[1])],
        &[start(), a, a_aux, undefined(b"b")],
        b"",
    );
    let [b, b_aux] = weak(b"b", 2);
    let second = object(&[], &[b, b_aux, undefined(b"a")], b"");
    let err = link(&[&first, &second]).unwrap_err();
    assert!(
        matches!(&err, PeLinkError::WeakCycle { symbol } if symbol == "a"),
        "{err:?}"
    );
    let [own, own_aux] = weak(b"own", 1);
    let itself = object(&[text(CODE, &[1])], &[start(), own, own_aux], b"");
    let err = link(&[&itself]).unwrap_err();
    assert!(matches!(err, PeLinkError::WeakCycle { .. }), "{err:?}");
}

#[test]
fn a_weak_default_may_be_weak_itself() {
    // `a` -> `b` -> `c`, defined at offset 8 of the code
    let [a, a_aux] = weak(b"a", 3);
    let [b, b_aux] = weak(b"b", 5);
    let c = sym(b"c", 8, 1, IMAGE_SYM_CLASS_EXTERNAL, 0);
    let o = object(&[text(CODE, &[1])], &[start(), a, a_aux, b, b_aux, c], b"");
    let out = link(&[&o]).unwrap();
    // `c` is 8 bytes past the field's start, 4 past its end
    assert_eq!(out.sections[0][..4], 4i32.to_le_bytes());
}

/// An object defining `dup` in a COMDAT of its own (`ANY`).
fn comdat_dup() -> Vec<u8> {
    let def = AuxSectionDefinition {
        length: 16,
        number_of_relocations: 0,
        number_of_linenumbers: 0,
        check_sum: 0,
        number: 0,
        selection: IMAGE_COMDAT_SELECT_ANY,
    };
    let syms = [
        sym(b".text", 0, 1, IMAGE_SYM_CLASS_STATIC, 1),
        def.to_bytes(),
        sym(b"dup", 0, 1, IMAGE_SYM_CLASS_EXTERNAL, 0),
    ];
    object(&[text(CODE | IMAGE_SCN_LNK_COMDAT, &[])], &syms, b"")
}

#[test]
fn two_strong_definitions_are_a_duplicate_unless_both_are_comdats() {
    let dup = |r: Result<PeLinked, PeLinkError>| match r {
        Err(PeLinkError::DuplicateSymbol { symbol, .. }) => symbol == "dup",
        _ => false,
    };
    let plain = object(
        &[text(CODE, &[1])],
        &[start(), sym(b"dup", 8, 1, IMAGE_SYM_CLASS_EXTERNAL, 0)],
        b"",
    );
    let other = object(
        &[text(CODE, &[])],
        &[sym(b"dup", 0, 1, IMAGE_SYM_CLASS_EXTERNAL, 0)],
        b"",
    );
    assert!(dup(link(&[&plain, &other])));
    assert!(dup(link(&[&plain, &comdat_dup()])));
    let calls = object(&[text(CODE, &[1])], &[start(), undefined(b"dup")], b"");
    assert!(link(&[&calls, &comdat_dup(), &comdat_dup()]).is_ok());
}

#[test]
fn a_program_definition_overrides_a_loaded_library_members() {
    // the program defines `dup` at 8 and calls `other`; the member that
    // defines `other` defines `dup` too and calls it
    let program = object(
        &[text(CODE, &[2])],
        &[
            start(),
            sym(b"dup", 8, 1, IMAGE_SYM_CLASS_EXTERNAL, 0),
            undefined(b"other"),
        ],
        b"",
    );
    let member = object(
        &[text(CODE, &[1])],
        &[
            sym(b"other", 0, 1, IMAGE_SYM_CLASS_EXTERNAL, 0),
            sym(b"dup", 8, 1, IMAGE_SYM_CLASS_EXTERNAL, 0),
        ],
        b"",
    );
    let archive = lib(&[&member]);
    let out = link_pe(&PeLinkInput {
        objects: vec![("p.obj", &program)],
        libs: PeLibs::Archives(vec![&archive]),
        entry: "start",
        crt_start: false,
    })
    .unwrap();
    // the member's call, at 16, reaches the program's `dup` at 8, not
    // its own at 24
    assert_eq!(out.sections[0].len(), 32);
    assert_eq!(out.sections[0][16..20], (-12i32).to_le_bytes());
    // the same two definitions both named on the link are refused
    let err = link(&[&program, &member]).unwrap_err();
    assert!(
        matches!(&err, PeLinkError::DuplicateSymbol { symbol, .. } if symbol == "dup"),
        "{err:?}"
    );
}
