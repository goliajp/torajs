//! An x64 console image with one import, a TLS directory and a base
//! relocation block, read the way `llvm-readobj` reads it.

mod common;
#[path = "data/image.rs"]
mod data;

use torajs_pe::*;

fn image() -> [u8; data::IMAGE_LEN] {
    let mut b = [0u8; data::IMAGE_LEN];
    common::fill(&mut b, data::IMAGE);
    b
}

fn section_bytes<'a>(b: &'a [u8], sections: &[SectionHeader], rva: u32) -> &'a [u8] {
    let s = sections
        .iter()
        .find(|s| s.virtual_address <= rva && rva < s.virtual_address + s.size_of_raw_data)
        .unwrap();
    &b[(s.pointer_to_raw_data + rva - s.virtual_address) as usize..]
}

#[test]
fn headers_match_llvm_readobj() {
    let b = image();
    let dos = DosHeader::parse(&b).unwrap();
    assert_eq!(dos, DosHeader::new(0x80));
    assert_eq!(dos.to_bytes()[..], b[..64]);
    assert_eq!(b[64..128], DOS_STUB);

    let at = coff_header_offset(&b).unwrap();
    assert_eq!(at, 0x84);
    let file = CoffFileHeader::parse(&b[at..]).unwrap();
    assert_eq!(file.machine, IMAGE_FILE_MACHINE_AMD64);
    assert_eq!(file.number_of_sections, 4);
    assert_eq!(file.size_of_optional_header, 240);
    assert_eq!(
        file.characteristics,
        IMAGE_FILE_EXECUTABLE_IMAGE | IMAGE_FILE_LARGE_ADDRESS_AWARE
    );
    assert_eq!(file.string_table_offset(), None);
    assert_eq!(file.to_bytes()[..], b[at..at + 20]);

    let opt = OptionalHeader64::parse(&b[at + 20..]).unwrap();
    assert_eq!(opt.to_bytes()[..], b[at + 20..at + 260]);
    assert_eq!(
        (
            opt.major_linker_version,
            opt.size_of_code,
            opt.size_of_initialized_data
        ),
        (14, 512, 1536)
    );
    assert_eq!(
        (opt.address_of_entry_point, opt.base_of_code),
        (0x1000, 0x1000)
    );
    assert_eq!(opt.image_base, 0x1_4000_0000);
    assert_eq!((opt.section_alignment, opt.file_alignment), (4096, 512));
    assert_eq!((opt.size_of_image, opt.size_of_headers), (20480, 1024));
    assert_eq!(opt.subsystem, IMAGE_SUBSYSTEM_WINDOWS_CUI);
    assert_eq!(
        opt.dll_characteristics,
        IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE
            | IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA
            | IMAGE_DLLCHARACTERISTICS_NX_COMPAT
            | IMAGE_DLLCHARACTERISTICS_TERMINAL_SERVER_AWARE
    );
    assert_eq!(opt.size_of_stack_reserve, 1_048_576);
    assert_eq!(opt.size_of_heap_commit, 4096);
    assert_eq!(opt.number_of_rva_and_sizes, 16);
    let dir = |i: usize| {
        let d = opt.data_directories[i];
        (d.virtual_address, d.size)
    };
    assert_eq!(dir(IMAGE_DIRECTORY_ENTRY_IMPORT), (0x2000, 0x28));
    assert_eq!(dir(IMAGE_DIRECTORY_ENTRY_BASERELOC), (0x4000, 0x10));
    assert_eq!(dir(IMAGE_DIRECTORY_ENTRY_TLS), (0x2068, 0x28));
    assert_eq!(dir(IMAGE_DIRECTORY_ENTRY_IAT), (0x2038, 0x10));
    let empty = opt.data_directories.iter().filter(|d| d.is_empty()).count();
    assert_eq!(empty, 12);
}

fn sections(b: &[u8]) -> [SectionHeader; 4] {
    let at = 0x84 + CoffFileHeader::SIZE + OptionalHeader64::SIZE;
    core::array::from_fn(|i| SectionHeader::parse(&b[at + i * SectionHeader::SIZE..]).unwrap())
}

#[test]
fn sections_match_llvm_readobj() {
    let b = image();
    let s = sections(&b);
    let expect: [(&[u8], u32, u32, u32, u32); 4] = [
        (b".text", 0x10, 0x1000, 0x400, 0x6000_0020),
        (b".rdata", 0x90, 0x2000, 0x600, 0x4000_0040),
        (b".data", 0x20, 0x3000, 0x800, 0xc000_0040),
        (b".reloc", 0x10, 0x4000, 0xa00, 0x4200_0040),
    ];
    for (h, (name, vsize, rva, ptr, flags)) in s.iter().zip(expect) {
        assert_eq!(h.name(), Ok(Name::Short(name)));
        assert_eq!(
            (h.virtual_size, h.virtual_address, h.pointer_to_raw_data),
            (vsize, rva, ptr)
        );
        assert_eq!(h.size_of_raw_data, 512);
        assert_eq!(h.characteristics, flags);
        assert_eq!(h.alignment(), None);
    }
    assert_ne!(s[3].characteristics & IMAGE_SCN_MEM_DISCARDABLE, 0);
}

#[test]
fn imports_tls_and_base_relocations_match_llvm_readobj() {
    let b = image();
    let s = sections(&b);

    let desc = ImportDescriptor::parse(section_bytes(&b, &s, 0x2000)).unwrap();
    assert_eq!(
        (desc.original_first_thunk, desc.first_thunk),
        (0x2028, 0x2038)
    );
    let dll = section_bytes(&b, &s, desc.name);
    assert_eq!(&dll[..13], b"KERNEL32.dll\0");
    assert!(
        ImportDescriptor::parse(section_bytes(&b, &s, 0x2014))
            .unwrap()
            .is_null()
    );
    for table in [desc.original_first_thunk, desc.first_thunk] {
        let t = section_bytes(&b, &s, table);
        let entry = u64::from_le_bytes(t[..8].try_into().unwrap());
        let Some(ImportThunk64::HintName(rva)) = ImportThunk64::from_u64(entry) else {
            panic!("ExitProcess is imported by name");
        };
        let hn = HintName::parse(section_bytes(&b, &s, rva)).unwrap();
        assert_eq!((hn.hint, hn.name), (0, &b"ExitProcess"[..]));
        assert_eq!(hn.size(), 14);
        let end = u64::from_le_bytes(t[8..16].try_into().unwrap());
        assert_eq!(ImportThunk64::from_u64(end), None);
    }

    let tls = TlsDirectory64::parse(section_bytes(&b, &s, 0x2068)).unwrap();
    assert_eq!(tls.start_address_of_raw_data, 0x1_4000_3000);
    assert_eq!(tls.end_address_of_raw_data, 0x1_4000_3008);
    assert_eq!(tls.address_of_index, 0x1_4000_3010);
    assert_eq!(tls.address_of_call_backs, 0x1_4000_3018);
    assert_eq!(tls.size_of_zero_fill, 0);
    assert_eq!(section_alignment(tls.characteristics), Some(8));

    let reloc = section_bytes(&b, &s, 0x4000);
    let block = BaseRelocationBlock::parse(reloc).unwrap();
    assert_eq!(block.virtual_address, 0x2000);
    assert_eq!(
        block.size_of_block,
        BaseRelocationBlock::size_for(4).unwrap()
    );
    assert_eq!(block.entry_count(), Some(4));
    for i in 0..4 {
        let at = BaseRelocationBlock::SIZE + 2 * i;
        let e = BaseRelocation::from_u16(u16::from_le_bytes([reloc[at], reloc[at + 1]]));
        assert_eq!(e, BaseRelocation::dir64(0x68 + 8 * i as u16));
    }
}
