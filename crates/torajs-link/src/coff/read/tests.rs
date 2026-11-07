use torajs_pe::{
    AuxWeakExternal, CoffFileHeader, CoffRelocation, CoffSymbol, IMAGE_FILE_MACHINE_AMD64,
    IMAGE_FILE_MACHINE_ARM64, IMAGE_REL_AMD64_ABSOLUTE, IMAGE_REL_AMD64_ADDR32,
    IMAGE_REL_AMD64_ADDR32NB, IMAGE_REL_AMD64_ADDR64, IMAGE_REL_AMD64_REL32,
    IMAGE_REL_AMD64_REL32_1, IMAGE_REL_AMD64_REL32_5, IMAGE_REL_AMD64_SECREL,
    IMAGE_REL_AMD64_SECTION, IMAGE_REL_AMD64_TOKEN, IMAGE_SCN_CNT_CODE,
    IMAGE_SCN_CNT_INITIALIZED_DATA, IMAGE_SCN_CNT_UNINITIALIZED_DATA, IMAGE_SCN_LNK_NRELOC_OVFL,
    IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_WRITE, IMAGE_SYM_CLASS_EXTERNAL, IMAGE_SYM_CLASS_STATIC,
    IMAGE_SYM_CLASS_WEAK_EXTERNAL, SectionHeader,
};
use torajs_rtimage::archive::ArMember;
use torajs_rtimage::member_name::MemberName;

use super::comdat::WeakExternal;
use super::object::{CoffMemberError, CoffMemberObj};
use crate::member_record::{
    MemberObject, RelocKind, RelocRecord, RelocTarget, SectionKind, SymbolPlace, SymbolScope,
};

/// One section of a synthetic object: name, characteristics, bytes
/// (the size of uninitialized data), relocations `(site, symbol, type)`.
pub(super) struct Sec<'s> {
    pub name: &'s [u8],
    pub flags: u32,
    pub data: Vec<u8>,
    pub relocs: Vec<(u32, u32, u16)>,
}

/// A symbol row (auxiliary records are rows too).
pub(super) fn sym(name: &[u8], value: u32, section: i16, class: u8, aux: u8) -> [u8; 18] {
    CoffSymbol {
        name: CoffSymbol::short_name(name).unwrap(),
        value,
        section_number: section,
        kind: 0,
        storage_class: class,
        number_of_aux_symbols: aux,
    }
    .to_bytes()
}

/// An x64 object of `secs` and `syms`, with `strings` (after the size
/// field) as its string table.
pub(super) fn object(secs: &[Sec<'_>], syms: &[[u8; 18]], strings: &[u8]) -> Vec<u8> {
    let mut at = CoffFileHeader::SIZE + secs.len() * SectionHeader::SIZE;
    let mut body = Vec::new();
    let mut headers = Vec::new();
    for s in secs {
        let uninit = s.flags & IMAGE_SCN_CNT_UNINITIALIZED_DATA != 0;
        let raw = if uninit { 0 } else { at + body.len() };
        if !uninit {
            body.extend_from_slice(&s.data);
        }
        let rel = if s.relocs.is_empty() {
            0
        } else {
            at + body.len()
        };
        for &(site, symbol, kind) in &s.relocs {
            let r = CoffRelocation {
                virtual_address: site,
                symbol_table_index: symbol,
                kind,
            };
            body.extend_from_slice(&r.to_bytes());
        }
        let name = SectionHeader::short_name(s.name)
            .or_else(|| SectionHeader::long_name(4))
            .unwrap();
        headers.push(SectionHeader {
            name,
            virtual_size: 0,
            virtual_address: 0,
            size_of_raw_data: s.data.len() as u32,
            pointer_to_raw_data: raw as u32,
            pointer_to_relocations: rel as u32,
            pointer_to_linenumbers: 0,
            number_of_relocations: s.relocs.len().min(0xffff) as u16,
            number_of_linenumbers: 0,
            characteristics: s.flags,
        });
    }
    at += body.len();
    let file = CoffFileHeader {
        machine: IMAGE_FILE_MACHINE_AMD64,
        number_of_sections: secs.len() as u16,
        time_date_stamp: 0,
        pointer_to_symbol_table: at as u32,
        number_of_symbols: syms.len() as u32,
        size_of_optional_header: 0,
        characteristics: 0,
    };
    let mut out = file.to_bytes().to_vec();
    headers
        .iter()
        .for_each(|h| out.extend_from_slice(&h.to_bytes()));
    out.extend_from_slice(&body);
    syms.iter().for_each(|s| out.extend_from_slice(s));
    out.extend_from_slice(&(strings.len() as u32 + 4).to_le_bytes());
    out.extend_from_slice(strings);
    out
}

pub(super) fn member(data: &[u8]) -> ArMember<'_> {
    ArMember {
        name: MemberName::new("m.obj"),
        data,
    }
}

const TEXT: u32 = IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE;
const DATA: u32 = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_WRITE;

fn reloc_object() -> Vec<u8> {
    let mut code = vec![0u8; 48];
    code[0..4].copy_from_slice(&(-8i32).to_le_bytes());
    code[8..16].copy_from_slice(&0x10u64.to_le_bytes());
    code[24..28].copy_from_slice(&3i32.to_le_bytes());
    code[40..42].copy_from_slice(&1u16.to_le_bytes());
    let text = Sec {
        name: b".text",
        flags: TEXT,
        data: code,
        relocs: vec![
            (0, 1, IMAGE_REL_AMD64_REL32),
            (4, 1, IMAGE_REL_AMD64_REL32_1),
            (8, 1, IMAGE_REL_AMD64_ADDR64),
            (16, 1, IMAGE_REL_AMD64_REL32_5),
            (20, 1, IMAGE_REL_AMD64_ABSOLUTE),
            (24, 1, IMAGE_REL_AMD64_ADDR32NB),
            (28, 1, IMAGE_REL_AMD64_ADDR32),
            (32, 1, IMAGE_REL_AMD64_SECREL),
            (40, 1, IMAGE_REL_AMD64_SECTION),
        ],
    };
    let tls = Sec {
        name: b".tls$",
        flags: DATA,
        data: vec![0; 8],
        relocs: vec![],
    };
    let syms = [
        sym(b".text", 0, 1, IMAGE_SYM_CLASS_STATIC, 0),
        sym(b"tv", 4, 2, IMAGE_SYM_CLASS_EXTERNAL, 0),
    ];
    object(&[text, tls], &syms, b"")
}

#[test]
fn each_x64_reloc_type_reads_with_its_implicit_addend() {
    let o = reloc_object();
    let obj = CoffMemberObj::parse(member(&o)).unwrap();
    let rec = |site, kind, addend| RelocRecord {
        site,
        target: RelocTarget::Symbol(1),
        kind,
        addend,
    };
    assert_eq!(
        obj.reloc_records(1).unwrap(),
        [
            rec(0, RelocKind::Rel32, -12),
            rec(4, RelocKind::Rel32, -5),
            rec(8, RelocKind::Abs64, 0x10),
            rec(16, RelocKind::Rel32, -9),
            rec(24, RelocKind::ImageRel32, 3),
            rec(28, RelocKind::Abs32, 0),
            rec(32, RelocKind::SecRel32, 0),
            rec(40, RelocKind::SectionIndex16, 1),
        ]
    );
    let syms = obj.symbol_records().unwrap();
    assert!(syms[1].is_tls && !syms[0].is_tls);
    assert_eq!(obj.section_records()[1].kind, SectionKind::TlsData);
}

#[test]
fn a_reloc_type_the_link_does_not_patch_is_refused_by_name() {
    let text = Sec {
        name: b".text",
        flags: TEXT,
        data: vec![0; 8],
        relocs: vec![(2, 0, IMAGE_REL_AMD64_TOKEN), (6, 0, IMAGE_REL_AMD64_REL32)],
    };
    let o = object(
        &[text],
        &[sym(b"f", 0, 1, IMAGE_SYM_CLASS_EXTERNAL, 0)],
        b"",
    );
    let obj = CoffMemberObj::parse(member(&o)).unwrap();
    let refused = |offset, kind| CoffMemberError::UnsupportedReloc {
        member: "m.obj".into(),
        section: 1,
        offset,
        kind,
    };
    assert_eq!(
        obj.reloc_records(1).unwrap_err(),
        refused(2, IMAGE_REL_AMD64_TOKEN)
    );
    // the 4-byte field at 6 runs past the 8 bytes
    let text = Sec {
        name: b".text",
        flags: TEXT,
        data: vec![0; 8],
        relocs: vec![(6, 0, IMAGE_REL_AMD64_REL32)],
    };
    let o = object(
        &[text],
        &[sym(b"f", 0, 1, IMAGE_SYM_CLASS_EXTERNAL, 0)],
        b"",
    );
    let obj = CoffMemberObj::parse(member(&o)).unwrap();
    assert_eq!(
        obj.reloc_records(1).unwrap_err(),
        refused(6, IMAGE_REL_AMD64_REL32)
    );
}

#[test]
fn an_overflowing_reloc_count_is_read_from_the_first_record() {
    let n = 0x1_0005u32;
    let relocs = (0..n)
        .map(|i| (if i == 0 { n } else { 0 }, 0, IMAGE_REL_AMD64_ADDR32NB))
        .collect();
    let text = Sec {
        name: b".rdata",
        flags: IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_LNK_NRELOC_OVFL,
        data: vec![0; 4],
        relocs,
    };
    let o = object(&[text], &[sym(b"r", 0, 1, IMAGE_SYM_CLASS_STATIC, 0)], b"");
    let obj = CoffMemberObj::parse(member(&o)).unwrap();
    assert_eq!(obj.relocs(1).unwrap().len(), n as usize - 1);
}

#[test]
fn symbols_read_by_class_and_section_number_with_aux_rows_skipped() {
    let bss = Sec {
        name: b".bss",
        flags: IMAGE_SCN_CNT_UNINITIALIZED_DATA | IMAGE_SCN_MEM_WRITE,
        data: vec![0; 16],
        relocs: vec![],
    };
    let weak = AuxWeakExternal {
        tag_index: 5,
        characteristics: 3,
    };
    let syms = [
        sym(b"common", 24, 0, IMAGE_SYM_CLASS_EXTERNAL, 0),
        sym(b"undef", 0, 0, IMAGE_SYM_CLASS_EXTERNAL, 0),
        sym(b"weak", 0, 0, IMAGE_SYM_CLASS_WEAK_EXTERNAL, 1),
        weak.to_bytes(),
        sym(b"@feat.00", 0x11, -1, IMAGE_SYM_CLASS_STATIC, 0),
        sym(b"dflt", 8, 1, IMAGE_SYM_CLASS_EXTERNAL, 0),
        sym(b"far", 0, 0x7ffeu16 as i16, IMAGE_SYM_CLASS_STATIC, 0),
    ];
    let o = object(&[bss], &syms[..6], b"");
    let obj = CoffMemberObj::parse(member(&o)).unwrap();
    let got: Vec<_> = obj
        .symbol_records()
        .unwrap()
        .iter()
        .map(|s| (s.index, s.name, s.scope, s.place))
        .collect();
    let g = SymbolScope::Global;
    assert_eq!(
        got,
        [
            (
                0,
                &b"common"[..],
                g,
                SymbolPlace::Common {
                    size: 24,
                    align: 32
                }
            ),
            (1, b"undef", g, SymbolPlace::Undefined),
            (2, b"weak", SymbolScope::Weak, SymbolPlace::Undefined),
            (
                4,
                b"@feat.00",
                SymbolScope::Local,
                SymbolPlace::Absolute(0x11)
            ),
            (
                5,
                b"dflt",
                g,
                SymbolPlace::Section {
                    ordinal: 1,
                    offset: 8
                }
            ),
        ]
    );
    let w = WeakExternal {
        index: 2,
        default: 5,
        search: 3,
    };
    assert_eq!(obj.weak_externals().unwrap(), [w]);
    assert_eq!(obj.section_records()[0].kind, SectionKind::Bss);
    assert!(!obj.section_records()[0].has_file_bytes);
    // a section number past the object's sections
    let o = object(&[], &syms[6..], b"");
    let obj = CoffMemberObj::parse(member(&o)).unwrap();
    assert_eq!(
        obj.symbol_records().unwrap_err(),
        CoffMemberError::NoSection { ordinal: 0x7ffe }
    );
}

#[test]
fn an_object_for_another_machine_or_a_bigobj_is_refused() {
    let mut o = object(&[], &[], b"");
    o[..2].copy_from_slice(&IMAGE_FILE_MACHINE_ARM64.to_le_bytes());
    assert_eq!(
        CoffMemberObj::parse(member(&o)).unwrap_err(),
        CoffMemberError::UnsupportedMachine { machine: 0xaa64 }
    );
    let big = [0, 0, 0xff, 0xff, 2, 0, 0x64, 0x86];
    assert_eq!(
        CoffMemberObj::parse(member(&big)).unwrap_err(),
        CoffMemberError::AnonymousObject { version: 2 }
    );
}
