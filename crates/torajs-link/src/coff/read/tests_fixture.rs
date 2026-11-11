//! `testdata/coff_mixed.lib`, built by clang, llvm-dlltool and
//! llvm-lib from `testdata/coff_mixed.c` (the commands are at its
//! top). Every expected number here is llvm-readobj's or llvm-nm's
//! reading of the same file.

use std::collections::BTreeSet;

use torajs_pe::{
    IMAGE_COMDAT_SELECT_ANY, IMAGE_COMDAT_SELECT_ASSOCIATIVE, IMAGE_COMDAT_SELECT_NODUPLICATES,
};

use super::archive::{CoffArMember, parse_coff_archive};
use super::comdat::{Comdat, WeakExternal};
use super::group::group_sections;
use super::import::ImportBy;
use super::object::CoffMemberObj;
use crate::member_record::{
    MemberObject, RelocKind, SectionKind, SymbolPlace, SymbolRecord, SymbolScope,
};

const LIB: &[u8] = include_bytes!("testdata/coff_mixed.lib");

fn object(i: usize) -> CoffMemberObj<'static> {
    let ar = parse_coff_archive(LIB).unwrap();
    let CoffArMember::Object(m) = ar.members[i] else {
        panic!("member {i} is an import");
    };
    CoffMemberObj::parse(m).unwrap()
}

fn undefined_globals<'a>(syms: &[SymbolRecord<'a>]) -> BTreeSet<&'a [u8]> {
    syms.iter()
        .filter(|s| s.scope == SymbolScope::Global && s.place == SymbolPlace::Undefined)
        .map(|s| s.name)
        .collect()
}

#[test]
fn the_archive_reads_imports_objects_and_its_index() {
    let ar = parse_coff_archive(LIB).unwrap();
    assert_eq!(ar.members.len(), 7);
    let imports: Vec<_> = ar.members[..3]
        .iter()
        .map(|m| match m {
            CoffArMember::Import { member, import } => {
                assert_eq!(
                    (member.name.as_bytes(), import.dll),
                    (&b"imported.dll"[..], &b"imported.dll"[..])
                );
                let by = match import.import_by() {
                    ImportBy::Name { name, .. } => Ok(name),
                    ImportBy::Ordinal(o) => Err(o),
                };
                (import.defined_symbols(), by)
            }
            CoffArMember::Object(_) => panic!("an object before the objects"),
        })
        .collect();
    let syms = |s: &[&[u8]]| s.iter().map(|s| s.to_vec()).collect::<Vec<_>>();
    assert_eq!(
        imports,
        [
            (syms(&[b"__imp_ByOrdinal", b"ByOrdinal"]), Err(5)),
            (syms(&[b"__imp_ImportedData"]), Ok(&b"ImportedData"[..])),
            (
                syms(&[b"__imp_ImportedFn", b"ImportedFn"]),
                Ok(&b"ImportedFn"[..])
            ),
        ]
    );
    let CoffArMember::Object(last) = ar.members[6] else {
        panic!("the last member is the object");
    };
    assert_eq!(last.name.as_bytes(), b"coff_mixed_fixture_object.obj");
    let at = |name: &[u8]| ar.index.iter().find(|(n, _)| *n == name).map(|(_, i)| *i);
    assert_eq!(at(b"__imp_ImportedFn"), Some(2));
    assert_eq!(at(b"use"), Some(6));
    assert_eq!(at(b"tls_counter"), Some(6));
    assert_eq!(at(b"__NULL_IMPORT_DESCRIPTOR"), Some(4));
}

#[test]
fn the_object_reads_as_llvm_readobj_reads_it() {
    let obj = object(6);
    let secs = obj.section_records();
    assert_eq!(secs.len(), 19);
    let rows = obj.symbols().unwrap();
    assert_eq!(rows.len(), 36);
    let raw: usize = rows.iter().map(|r| 1 + r.aux.len() / 18).sum();
    assert_eq!(raw, 57);
    let counts: Vec<_> = (1..=19)
        .map(|o| (o, obj.reloc_records(o).unwrap().len()))
        .filter(|&(_, n)| n > 0)
        .collect();
    assert_eq!(
        counts,
        [
            (4, 2),
            (5, 11),
            (8, 1),
            (11, 1),
            (12, 8),
            (16, 4),
            (17, 8),
            (18, 2),
            (19, 3)
        ]
    );
    let kind = |o: u32| secs[o as usize - 1].kind;
    assert_eq!(kind(1), SectionKind::Text);
    assert_eq!(kind(6), SectionKind::TlsData);
    assert_eq!(kind(8), SectionKind::ReadOnly);
    assert_eq!(kind(10), SectionKind::Bss);
    assert_eq!(kind(12), SectionKind::NonAlloc);
    assert_eq!(kind(14), SectionKind::NonAlloc);
    assert_eq!(kind(15), SectionKind::ReadOnly);
    assert_eq!(kind(19), SectionKind::ReadOnly);
    assert_eq!(secs[8].name, b".rdata$long_group_name");
    let k = |o| -> Vec<_> {
        obj.reloc_records(o)
            .unwrap()
            .iter()
            .map(|r| r.kind)
            .collect()
    };
    assert_eq!(k(4), [RelocKind::Rel32, RelocKind::SecRel32]);
    assert_eq!(k(19), [RelocKind::ImageRel32; 3]);
    assert_eq!(k(8), [RelocKind::Abs64]);
    assert_eq!(
        &k(12)[..2],
        [RelocKind::SecRel32, RelocKind::SectionIndex16]
    );
}

#[test]
fn the_object_names_what_llvm_nm_calls_undefined() {
    let obj = object(6);
    let syms = obj.symbol_records().unwrap();
    let want: BTreeSet<&[u8]> = [
        &b"__imp_ImportedData"[..],
        b"__imp_ImportedFn",
        b"_tls_index",
        b"ext_fn",
        b"far_away",
    ]
    .into();
    assert_eq!(undefined_globals(&syms), want);
    let tls: Vec<_> = syms.iter().filter(|s| s.is_tls).map(|s| s.name).collect();
    assert_eq!(tls, [&b".tls$"[..], b"tls_counter"]);
    let w = WeakExternal {
        index: 52,
        default: 54,
        search: 3,
    };
    assert_eq!(obj.weak_externals().unwrap(), [w]);
    // the import descriptor's `.idata$4` / `.idata$5` are section
    // references, not undefined externals; llvm-dlltool starts the thunk
    // terminator's name with a DEL byte, which llvm-nm prints as is
    let desc = object(5);
    let want: BTreeSet<&[u8]> = [
        &b"__NULL_IMPORT_DESCRIPTOR"[..],
        b"\x7fimported_NULL_THUNK_DATA",
    ]
    .into();
    assert_eq!(undefined_globals(&desc.symbol_records().unwrap()), want);
}

#[test]
fn comdats_and_groups_read_as_the_object_declares_them() {
    let obj = object(6);
    let comdats = obj.comdats().unwrap();
    assert_eq!(comdats.len(), 11);
    let of = |s| *comdats.iter().find(|c| c.section == s).unwrap();
    let c = |section, selection, key, associated| Comdat {
        section,
        selection,
        key,
        associated,
    };
    assert_eq!(of(4), c(4, IMAGE_COMDAT_SELECT_NODUPLICATES, Some(8), None));
    assert_eq!(of(7), c(7, IMAGE_COMDAT_SELECT_ANY, Some(19), None));
    assert_eq!(
        of(15),
        c(15, IMAGE_COMDAT_SELECT_ASSOCIATIVE, None, Some(5))
    );
    assert_eq!(
        of(18),
        c(18, IMAGE_COMDAT_SELECT_ASSOCIATIVE, None, Some(7))
    );
    let names: Vec<_> = obj
        .section_records()
        .iter()
        .map(|s| (s.ordinal, s.name))
        .collect();
    let rdata = group_sections(&names)
        .into_iter()
        .find(|g| g.name == b".rdata")
        .unwrap();
    assert_eq!(rdata.members, [11, 9]);
}
