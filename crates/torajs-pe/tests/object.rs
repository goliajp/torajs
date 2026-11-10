//! An x64 COFF object from `llvm-mc`: long section and symbol names, a
//! COMDAT section, a weak external, and REL32 / ADDR64 / ADDR32NB /
//! SECREL relocations, read the way `llvm-readobj` reads it.

mod common;
#[path = "data/object.rs"]
mod data;

use torajs_pe::*;

/// A relocation as `llvm-readobj` lists it: offset, symbol index, type.
type Reloc = (u32, u32, u16);

fn object() -> [u8; data::OBJECT_LEN] {
    let mut b = [0u8; data::OBJECT_LEN];
    common::fill(&mut b, data::OBJECT);
    b
}

#[test]
fn sections_and_relocations_match_llvm_readobj() {
    let b = object();
    let file = CoffFileHeader::parse(&b).unwrap();
    assert_eq!(file.machine, IMAGE_FILE_MACHINE_AMD64);
    assert_eq!(file.number_of_sections, 6);
    assert_eq!(
        (file.pointer_to_symbol_table, file.number_of_symbols),
        (0x189, 21)
    );
    assert_eq!((file.size_of_optional_header, file.characteristics), (0, 0));
    let strtab_at = file.string_table_offset().unwrap() as usize;
    let strings = StringTable::parse(&b[strtab_at..]).unwrap();
    assert_eq!(strings.as_bytes().len(), 111);
    assert_eq!(strtab_at + 111, b.len());

    let expect: [(&[u8], u32, u32, &[Reloc]); 6] = [
        (
            b".text",
            31,
            0x6030_0020,
            &[
                (0x7, 14, IMAGE_REL_AMD64_REL32),
                (0xd, 15, IMAGE_REL_AMD64_REL32),
                (0x16, 16, IMAGE_REL_AMD64_REL32),
            ],
        ),
        (
            b".data",
            16,
            0xc040_0040,
            &[
                (0x0, 13, IMAGE_REL_AMD64_ADDR64),
                (0x8, 13, IMAGE_REL_AMD64_ADDR32NB),
                (0xc, 17, IMAGE_REL_AMD64_SECREL),
            ],
        ),
        (b".bss", 0, 0xc030_0080, &[]),
        (b".text$inl", 1, 0x6010_1020, &[]),
        (b".rdata$a_long_section_name", 3, 0x4010_0040, &[]),
        (
            b".tls$",
            12,
            0xc030_0040,
            &[(0x4, 18, IMAGE_REL_AMD64_ADDR64)],
        ),
    ];
    for (i, (name, size, flags, relocs)) in expect.into_iter().enumerate() {
        let h = SectionHeader::parse(&b[CoffFileHeader::SIZE + i * SectionHeader::SIZE..]).unwrap();
        assert_eq!(h.name().unwrap().resolve(&strings), Ok(name));
        assert_eq!((h.size_of_raw_data, h.characteristics), (size, flags));
        assert_eq!((h.virtual_size, h.virtual_address), (0, 0));
        assert_eq!(usize::from(h.number_of_relocations), relocs.len());
        for (k, &(va, sym, kind)) in relocs.iter().enumerate() {
            let at = h.pointer_to_relocations as usize + k * CoffRelocation::SIZE;
            let r = CoffRelocation::parse(&b[at..]).unwrap();
            assert_eq!(
                (r.virtual_address, r.symbol_table_index, r.kind),
                (va, sym, kind)
            );
            assert_eq!(r.to_bytes()[..], b[at..at + 10]);
        }
    }
    let inl = SectionHeader::parse(&b[CoffFileHeader::SIZE + 3 * SectionHeader::SIZE..]).unwrap();
    assert_eq!(inl.name(), Ok(Name::Long(74)));
    assert_eq!(inl.alignment(), Some(1));
    assert_ne!(inl.characteristics & IMAGE_SCN_LNK_COMDAT, 0);
}

#[test]
fn symbols_match_llvm_readobj() {
    let b = object();
    let file = CoffFileHeader::parse(&b).unwrap();
    let base = file.pointer_to_symbol_table as usize;
    let strings = StringTable::parse(&b[file.string_table_offset().unwrap() as usize..]).unwrap();
    let record = |i: usize| &b[base + i * CoffSymbol::SIZE..];

    // (index, name, section number, storage class, aux records)
    let expect: [(usize, &[u8], i16, u8, u8); 14] = [
        (0, b".text", 1, IMAGE_SYM_CLASS_STATIC, 1),
        (2, b".data", 2, IMAGE_SYM_CLASS_STATIC, 1),
        (4, b".bss", 3, IMAGE_SYM_CLASS_STATIC, 1),
        (6, b".text$inl", 4, IMAGE_SYM_CLASS_STATIC, 1),
        (8, b"inl", 4, IMAGE_SYM_CLASS_EXTERNAL, 0),
        (
            9,
            b".rdata$a_long_section_name",
            5,
            IMAGE_SYM_CLASS_STATIC,
            1,
        ),
        (11, b".tls$", 6, IMAGE_SYM_CLASS_STATIC, 1),
        (13, b"main", 1, IMAGE_SYM_CLASS_EXTERNAL, 0),
        (14, b"counter", 2, IMAGE_SYM_CLASS_EXTERNAL, 0),
        (
            15,
            b"a_symbol_name_longer_than_eight",
            0,
            IMAGE_SYM_CLASS_EXTERNAL,
            0,
        ),
        (16, b"ExitProcess", 0, IMAGE_SYM_CLASS_EXTERNAL, 0),
        (17, b"tlsvar", 6, IMAGE_SYM_CLASS_EXTERNAL, 0),
        (18, b"weakfn", 0, IMAGE_SYM_CLASS_WEAK_EXTERNAL, 1),
        (
            20,
            b".weak.weakfn.default.main",
            IMAGE_SYM_ABSOLUTE,
            IMAGE_SYM_CLASS_EXTERNAL,
            0,
        ),
    ];
    let mut next = 0;
    for (i, name, section, class, aux) in expect {
        assert_eq!(i, next, "records are contiguous");
        let s = CoffSymbol::parse(record(i)).unwrap();
        assert_eq!(s.name().resolve(&strings), Ok(name));
        assert_eq!((s.section_number, s.storage_class), (section, class));
        assert_eq!(s.number_of_aux_symbols, aux);
        assert_eq!(s.value, 0);
        assert!(!s.is_common());
        assert_eq!(s.to_bytes()[..], record(i)[..18]);
        next = i + 1 + usize::from(aux);
    }
    assert_eq!(next, file.number_of_symbols as usize);
    assert!(CoffSymbol::parse(record(13)).unwrap().is_function());
    assert!(!CoffSymbol::parse(record(14)).unwrap().is_function());

    // (aux index, length, relocations, checksum, number, selection)
    let defs = [
        (1, 31, 3, 0x4e8b_66b7, 1, 0),
        (3, 16, 3, 0, 2, 0),
        (5, 0, 0, 0, 3, 0),
        (7, 1, 0, 0x026d_930a, 4, IMAGE_COMDAT_SELECT_ANY),
        (10, 3, 0, 0xaafd_590f, 5, 0),
        (12, 12, 1, 0x7498_e98f, 6, 0),
    ];
    for (i, len, relocs, sum, number, sel) in defs {
        let a = AuxSectionDefinition::parse(record(i)).unwrap();
        assert_eq!((a.length, a.number_of_relocations), (len, relocs));
        assert_eq!((a.check_sum, a.number, a.selection), (sum, number, sel));
        assert_eq!(a.to_bytes()[..], record(i)[..18]);
    }
    let weak = AuxWeakExternal::parse(record(19)).unwrap();
    assert_eq!(weak.tag_index, 20);
    assert_eq!(weak.characteristics, IMAGE_WEAK_EXTERN_SEARCH_ALIAS);
}
