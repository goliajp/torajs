use torajs_elf::{
    EI_CLASS, EI_DATA, EI_NIDENT, EI_VERSION, ELFCLASS64, ELFDATA2LSB, ELFMAG, EM_AARCH64, ET_REL,
    EV_CURRENT, Elf64Ehdr, Elf64Rela, Elf64Shdr, Elf64Sym, R_AARCH64_CALL26,
    R_AARCH64_TLSDESC_CALL, R_AARCH64_TLSGD_ADR_PAGE21, R_AARCH64_TLSLE_ADD_TPREL_HI12, SHF_ALLOC,
    SHF_EXECINSTR, SHF_INFO_LINK, SHT_PROGBITS, SHT_RELA, SHT_STRTAB, SHT_SYMTAB, STB_GLOBAL,
    STB_LOCAL, STT_FUNC, STT_SECTION, TlsModel,
};
use torajs_rtimage::archive::ArMember;
use torajs_rtimage::member_name::MemberName;

use super::archive::tests::gnu_archive;
use super::census::{CensusError, census};
use super::member_obj::{ElfMemberError, ElfMemberObj, SymSection};

fn shdr(name: u32, kind: u32, flags: u64, offset: usize, size: usize) -> Elf64Shdr {
    Elf64Shdr {
        name,
        kind,
        flags,
        addr: 0,
        offset: offset as u64,
        size: size as u64,
        link: 0,
        info: 0,
        addralign: 8,
        entsize: 0,
    }
}

/// An AArch64 `ET_REL` with `.text` (two instructions), its `.rela.text`
/// of `relocs` against symbol 2, and a symbol table holding a section
/// symbol, a defined global `f` and an undefined global `g`.
fn object(relocs: &[(u64, u32)]) -> Vec<u8> {
    let shstr = b"\0.text\0.rela.text\0.symtab\0.strtab\0.shstrtab\0";
    let strtab = b"\0f\0g\0";
    let mut syms = Vec::new();
    for s in [
        Elf64Sym::parse(&[0; 24]).unwrap(),
        Elf64Sym {
            name: 0,
            info: Elf64Sym::info_of(STB_LOCAL, STT_SECTION),
            other: 0,
            shndx: 1,
            value: 0,
            size: 0,
        },
        Elf64Sym {
            name: 1,
            info: Elf64Sym::info_of(STB_GLOBAL, STT_FUNC),
            other: 0,
            shndx: 1,
            value: 0,
            size: 8,
        },
        Elf64Sym {
            name: 3,
            info: Elf64Sym::info_of(STB_GLOBAL, STT_FUNC),
            other: 0,
            shndx: 0,
            value: 0,
            size: 0,
        },
    ] {
        syms.extend_from_slice(&s.to_bytes());
    }
    let mut rela = Vec::new();
    for &(off, t) in relocs {
        rela.extend_from_slice(&Elf64Rela::new(off, 3, t, 0).to_bytes());
    }
    let mut body = vec![0u8; Elf64Ehdr::SIZE];
    let mut place = |b: &[u8]| {
        let at = body.len();
        body.extend_from_slice(b);
        while !body.len().is_multiple_of(8) {
            body.push(0);
        }
        (at, b.len())
    };
    let text = place(&[0x94000000u32.to_le_bytes(), 0xd65f03c0u32.to_le_bytes()].concat());
    let rela_at = place(&rela);
    let sym_at = place(&syms);
    let str_at = place(strtab);
    let shstr_at = place(shstr);
    let mut rela_h = shdr(7, SHT_RELA, SHF_INFO_LINK, rela_at.0, rela_at.1);
    (rela_h.link, rela_h.info, rela_h.entsize) = (3, 1, 24);
    let mut sym_h = shdr(18, SHT_SYMTAB, 0, sym_at.0, sym_at.1);
    (sym_h.link, sym_h.info, sym_h.entsize) = (4, 2, 24);
    let headers = [
        shdr(0, 0, 0, 0, 0),
        shdr(1, SHT_PROGBITS, SHF_ALLOC | SHF_EXECINSTR, text.0, text.1),
        rela_h,
        sym_h,
        shdr(26, SHT_STRTAB, 0, str_at.0, str_at.1),
        shdr(34, SHT_STRTAB, 0, shstr_at.0, shstr_at.1),
    ];
    let shoff = body.len();
    for h in headers {
        body.extend_from_slice(&h.to_bytes());
    }
    let mut ident = [0u8; EI_NIDENT];
    ident[..4].copy_from_slice(&ELFMAG);
    (ident[EI_CLASS], ident[EI_DATA], ident[EI_VERSION]) = (ELFCLASS64, ELFDATA2LSB, EV_CURRENT);
    let eh = Elf64Ehdr {
        ident,
        kind: ET_REL,
        machine: EM_AARCH64,
        version: 1,
        entry: 0,
        phoff: 0,
        shoff: shoff as u64,
        flags: 0,
        ehsize: 64,
        phentsize: 0,
        phnum: 0,
        shentsize: 64,
        shnum: headers.len() as u16,
        shstrndx: 5,
    };
    body[..Elf64Ehdr::SIZE].copy_from_slice(&eh.to_bytes());
    body
}

fn member(data: &[u8]) -> ArMember<'_> {
    ArMember {
        name: MemberName::new("m.o"),
        data,
    }
}

#[test]
fn reads_sections_symbols_and_relocs() {
    let o = object(&[(0, R_AARCH64_CALL26), (4, R_AARCH64_TLSLE_ADD_TPREL_HI12)]);
    let obj = ElfMemberObj::parse(member(&o)).unwrap();
    let names: Vec<&[u8]> = obj.sections().iter().map(|s| s.name).collect();
    assert_eq!(
        names,
        [
            &b""[..],
            b".text",
            b".rela.text",
            b".symtab",
            b".strtab",
            b".shstrtab"
        ]
    );
    assert_eq!(obj.payload(1).unwrap().len(), 8);
    let syms = obj.symbols().unwrap();
    assert_eq!(syms.len(), 3);
    assert_eq!(
        (syms[1].name, syms[1].section),
        (&b"f"[..], SymSection::Index(1))
    );
    assert_eq!(
        (syms[2].name, syms[2].section),
        (&b"g"[..], SymSection::Undefined)
    );
    let relocs = obj.relocs().unwrap();
    assert_eq!(relocs.len(), 2);
    assert!(relocs.iter().all(|r| r.target == 1 && r.rela.sym() == 3));
    assert_eq!(relocs[1].rela.r_type(), R_AARCH64_TLSLE_ADD_TPREL_HI12);
}

#[test]
fn refuses_tls_outside_local_exec_and_names_the_member() {
    for (t, model) in [
        (R_AARCH64_TLSDESC_CALL, TlsModel::Descriptor),
        (R_AARCH64_TLSGD_ADR_PAGE21, TlsModel::GeneralDynamic),
    ] {
        let o = object(&[(4, t)]);
        let err = ElfMemberObj::parse(member(&o))
            .unwrap()
            .relocs()
            .unwrap_err();
        assert_eq!(
            err,
            ElfMemberError::UnsupportedTls {
                member: "m.o".into(),
                section: 1,
                offset: 4,
                r_type: t,
                model,
            }
        );
    }
}

#[test]
fn refuses_a_non_aarch64_object() {
    let mut o = object(&[]);
    o[18] = 62; // EM_X86_64
    assert_eq!(
        ElfMemberObj::parse(member(&o)).unwrap_err(),
        ElfMemberError::NotAarch64Object {
            kind: ET_REL,
            machine: 62
        }
    );
}

#[test]
fn census_counts_an_archive_and_fails_on_a_bad_member() {
    let a = object(&[(0, R_AARCH64_CALL26)]);
    let b = object(&[(0, R_AARCH64_CALL26), (4, R_AARCH64_TLSLE_ADD_TPREL_HI12)]);
    let c = census(&gnu_archive(&[
        ("a.o", a.as_slice()),
        ("a-much-longer-name.o", b.as_slice()),
    ]))
    .unwrap();
    assert_eq!((c.members, c.max_sections), (2, 6));
    assert_eq!(
        (c.defined_globals, c.defined_locals, c.undefined),
        (2, 2, 2)
    );
    assert_eq!(c.relocs[&R_AARCH64_CALL26], 2);
    assert_eq!(c.relocs[&R_AARCH64_TLSLE_ADD_TPREL_HI12], 1);

    let bad = object(&[(0, R_AARCH64_TLSDESC_CALL)]);
    let err = census(&gnu_archive(&[
        ("a.o", a.as_slice()),
        ("bad.o", bad.as_slice()),
    ]))
    .unwrap_err();
    assert!(matches!(
        err,
        CensusError::Member(ElfMemberError::UnsupportedTls { ref member, .. }) if member == "bad.o"
    ));
}

/// Overwrite one `u64` field (`sh_offset` at 24, `sh_size` at 32) of
/// section header `index` in `o`.
fn set_shdr_u64(o: &mut [u8], index: usize, field: usize, value: u64) {
    let shoff = u64::from_le_bytes(o[40..48].try_into().unwrap()) as usize;
    let at = shoff + index * Elf64Shdr::SIZE + field;
    o[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn payload_refuses_a_missing_section_and_one_past_the_member() {
    let mut o = object(&[]);
    let len = o.len() as u64;
    set_shdr_u64(&mut o, 1, 24, len - 4);
    let obj = ElfMemberObj::parse(member(&o)).unwrap();
    assert_eq!(
        obj.payload(6).unwrap_err(),
        ElfMemberError::NoSection { index: 6 }
    );
    assert_eq!(
        obj.payload(1).unwrap_err(),
        ElfMemberError::Truncated {
            what: "section payload"
        }
    );
    assert_eq!(obj.payload(0).unwrap(), &[] as &[u8]);
}

#[test]
fn refuses_a_symbol_table_with_a_partial_row() {
    let mut o = object(&[]);
    set_shdr_u64(&mut o, 3, 32, 4 * Elf64Sym::SIZE as u64 - 1);
    let obj = ElfMemberObj::parse(member(&o)).unwrap();
    assert_eq!(
        obj.symbols().unwrap_err(),
        ElfMemberError::Truncated {
            what: "symbol table"
        }
    );
}

#[test]
fn refuses_a_relocation_table_with_a_partial_row() {
    let mut o = object(&[(0, R_AARCH64_CALL26), (4, R_AARCH64_CALL26)]);
    set_shdr_u64(&mut o, 2, 32, 2 * Elf64Rela::SIZE as u64 - 8);
    let obj = ElfMemberObj::parse(member(&o)).unwrap();
    assert_eq!(
        obj.relocs().unwrap_err(),
        ElfMemberError::Truncated {
            what: "relocations"
        }
    );
}

#[test]
fn refuses_a_name_outside_its_string_table() {
    let mut o = object(&[]);
    // `.strtab` holds "\0f\0g\0"; cut to "\0f", `f` loses its NUL and
    // `g` (offset 3) falls outside the table
    set_shdr_u64(&mut o, 4, 32, 2);
    let obj = ElfMemberObj::parse(member(&o)).unwrap();
    assert_eq!(
        obj.symbols().unwrap_err(),
        ElfMemberError::Truncated {
            what: "symbol names"
        }
    );
}

#[test]
fn records_classify_sections_relocs_and_symbols() {
    use torajs_elf::R_AARCH64_ADD_ABS_LO12_NC;

    use crate::member_record::{
        MemberObject, RelocKind, RelocRecord, RelocTarget, SectionKind, SymbolPlace, SymbolScope,
    };

    let o = object(&[(0, R_AARCH64_CALL26), (4, R_AARCH64_ADD_ABS_LO12_NC)]);
    let obj = ElfMemberObj::parse(member(&o)).unwrap();
    let kinds: Vec<_> = obj
        .section_records()
        .iter()
        .map(|r| (r.ordinal, r.name, r.kind, r.has_file_bytes, r.align_log2))
        .collect();
    assert_eq!(
        kinds,
        [
            (1, &b".text"[..], SectionKind::Text, true, 3),
            (2, b".rela.text", SectionKind::NonAlloc, true, 3),
            (3, b".symtab", SectionKind::NonAlloc, true, 3),
            (4, b".strtab", SectionKind::NonAlloc, true, 3),
            (5, b".shstrtab", SectionKind::NonAlloc, true, 3),
        ]
    );
    assert_eq!(obj.text_ordinal(), Some(1));
    assert_eq!(
        obj.reloc_records(1).unwrap(),
        [
            RelocRecord {
                site: 0,
                target: RelocTarget::Symbol(3),
                kind: RelocKind::Branch26,
                addend: 0
            },
            RelocRecord {
                site: 4,
                target: RelocTarget::Symbol(3),
                kind: RelocKind::PageLo12,
                addend: 0
            },
        ]
    );
    assert_eq!(obj.reloc_records(2).unwrap(), []);
    let syms: Vec<_> = obj
        .symbol_records()
        .unwrap()
        .iter()
        .map(|s| (s.index, s.name, s.scope, s.place, s.is_tls))
        .collect();
    assert_eq!(
        syms,
        [
            (
                1,
                &b""[..],
                SymbolScope::Local,
                SymbolPlace::Section {
                    ordinal: 1,
                    offset: 0
                },
                false
            ),
            (
                2,
                b"f",
                SymbolScope::Global,
                SymbolPlace::Section {
                    ordinal: 1,
                    offset: 0
                },
                false
            ),
            (3, b"g", SymbolScope::Global, SymbolPlace::Undefined, false),
        ]
    );
    let mut buf = Vec::new();
    obj.section_payload_into(1, &mut buf);
    assert_eq!(buf.len(), 8);
}

#[test]
fn a_reloc_type_the_link_does_not_patch_is_refused_by_name() {
    use crate::member_record::MemberObject;

    let o = object(&[(0, 9999)]);
    let obj = ElfMemberObj::parse(member(&o)).unwrap();
    assert_eq!(
        obj.reloc_records(1).unwrap_err(),
        ElfMemberError::UnsupportedReloc {
            member: "m.o".into(),
            section: 1,
            offset: 0,
            r_type: 9999
        }
    );
}
