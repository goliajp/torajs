//! A minimal console image: `main` reads a thread-local through the
//! TLS index and exits with it through an import stub to
//! `KERNEL32.dll!ExitProcess`, with one `.pdata` entry and its unwind
//! info, and one 64-bit address at the start of `.data`. Set `TORAJS_PE_SAMPLE` to a path to keep the image for
//! `llvm-readobj` / `llvm-objdump`.

use torajs_pe::*;
use torajs_target::Isa;

use super::image::write_pe;
use super::layout::*;
use crate::isa_ops::IsaOps;

const CODE: u32 = IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ;
const RDATA: u32 = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ;
const DATA: u32 = RDATA | IMAGE_SCN_MEM_WRITE;
const BSS: u32 = IMAGE_SCN_CNT_UNINITIALIZED_DATA | IMAGE_SCN_MEM_READ | IMAGE_SCN_MEM_WRITE;
const STUB_AT: usize = 48;
const TEXT_LEN: u32 = STUB_AT as u32 + 6;
const MAIN_LEN: u32 = 35;
/// version 1, 4-byte prologue, one code: at 4, UWOP_ALLOC_SMALL 40
const XDATA: [u8; 8] = [0x01, 0x04, 0x01, 0x00, 0x04, 0x42, 0x00, 0x00];
/// The RVA of `.data`, holding the image's one 64-bit address.
const DATA_SITE: u32 = 0x2000;

fn sec(name: &'static str, file_size: u32, virtual_size: u32, flags: u32) -> SectionShape {
    SectionShape {
        name,
        file_size,
        virtual_size,
        characteristics: flags,
    }
}

fn shape() -> PeShape {
    PeShape {
        sections: vec![
            sec(".text", TEXT_LEN, TEXT_LEN, CODE),
            sec(".data", 16, 16, DATA),
            sec(".bss", 0, 0x100, BSS),
            sec(".tls", 8, 16, DATA),
            sec(".pdata", 12, 12, RDATA),
            sec(".xdata", 8, 8, RDATA),
        ],
        imports: vec![PeImport {
            dll: "KERNEL32.dll".into(),
            symbols: vec!["ExitProcess".into()],
        }],
        tls: Some(TlsShape {
            section: 3,
            align: 8,
            callbacks: None,
        }),
        exception: Some(4),
        base_relocs: true,
    }
}

fn rel32(field_end: u64, target: u64) -> [u8; 4] {
    (target.wrapping_sub(field_end) as i32).to_le_bytes()
}

fn text(layout: &PeLayout) -> Vec<u8> {
    let t = layout.section_va(0).unwrap();
    let ops = IsaOps::of(Isa::X86_64);
    let stub = t + STUB_AT as u64;
    let mut b = vec![0x48, 0x83, 0xec, 0x28, 0x8b, 0x05];
    b.extend(rel32(t + 10, layout.tls_index_va().unwrap()));
    b.extend([0x65, 0x48, 0x8b, 0x0c, 0x25, 0x58, 0, 0, 0]);
    b.extend([0x48, 0x8b, 0x0c, 0xc1, 0x8b, 0x89, 0, 0, 0, 0, 0xe8]);
    b.extend(rel32(t + 34, stub));
    b.push(0xcc);
    assert_eq!(b.len() as u32, MAIN_LEN);
    b.resize(STUB_AT, 0xcc);
    let stubs = layout.write_import_stubs(&mut b, ops.write_stub, ops.stub_size, stub);
    assert_eq!(stubs, [stub]);
    b
}

fn image() -> (PeLayout, Vec<u8>) {
    let layout = PeLayout::new(shape()).unwrap();
    let text = text(&layout);
    let rva = |i: usize| (layout.section_va(i).unwrap() - IMAGE_BASE) as u32;
    let mut pdata = Vec::new();
    for v in [rva(0), rva(0) + MAIN_LEN, rva(5)] {
        pdata.extend(v.to_le_bytes());
    }
    let tls = 42u64.to_le_bytes();
    let data = [7u8; 16];
    let bytes: [&[u8]; 6] = [&text, &data, &[], &tls, &pdata, &XDATA];
    let out = write_pe(&layout, &bytes, &[DATA_SITE], layout.section_va(0).unwrap()).unwrap();
    if let Some(path) = std::env::var_os("TORAJS_PE_SAMPLE") {
        std::fs::write(path, &out).unwrap();
    }
    (layout, out)
}

fn headers(b: &[u8]) -> (CoffFileHeader, OptionalHeader64, Vec<SectionHeader>) {
    let at = coff_header_offset(b).unwrap();
    let file = CoffFileHeader::parse(&b[at..]).unwrap();
    let opt = OptionalHeader64::parse(&b[at + 20..]).unwrap();
    let table = at + 20 + usize::from(file.size_of_optional_header);
    let sections = (0..usize::from(file.number_of_sections))
        .map(|i| SectionHeader::parse(&b[table + 40 * i..]).unwrap())
        .collect();
    (file, opt, sections)
}

fn at_rva<'a>(b: &'a [u8], sections: &[SectionHeader], rva: u32) -> &'a [u8] {
    let s = sections
        .iter()
        .find(|s| (s.virtual_address..s.virtual_address + s.size_of_raw_data).contains(&rva))
        .unwrap();
    &b[(s.pointer_to_raw_data + rva - s.virtual_address) as usize..]
}

#[test]
fn headers_describe_a_relocatable_console_image() {
    let (_, b) = image();
    let (file, opt, sections) = headers(&b);
    assert_eq!(file.machine, IMAGE_FILE_MACHINE_AMD64);
    assert_eq!(file.number_of_sections, 8);
    assert_eq!(
        file.characteristics,
        IMAGE_FILE_EXECUTABLE_IMAGE | IMAGE_FILE_LARGE_ADDRESS_AWARE
    );
    assert_eq!(opt.image_base, 0x1_4000_0000);
    assert_eq!((opt.section_alignment, opt.file_alignment), (0x1000, 0x200));
    assert_eq!(
        (opt.address_of_entry_point, opt.base_of_code),
        (0x1000, 0x1000)
    );
    assert_eq!((opt.size_of_headers, opt.size_of_image), (0x400, 0x9000));
    assert_eq!(opt.size_of_stack_reserve, 16 << 20);
    assert_eq!(opt.subsystem, IMAGE_SUBSYSTEM_WINDOWS_CUI);
    assert_eq!(
        opt.dll_characteristics,
        IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE
            | IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA
            | IMAGE_DLLCHARACTERISTICS_NX_COMPAT
            | IMAGE_DLLCHARACTERISTICS_TERMINAL_SERVER_AWARE
    );
    assert_eq!(
        (opt.size_of_code, opt.size_of_uninitialized_data),
        (0x200, 0x200)
    );
    assert_eq!(opt.size_of_initialized_data, 6 * 0x200);
    let names: Vec<_> = sections.iter().map(|s| s.name().unwrap()).collect();
    let want = [
        ".text", ".data", ".bss", ".tls", ".pdata", ".xdata", ".idata", ".reloc",
    ];
    for (n, w) in names.iter().zip(want) {
        assert_eq!(*n, Name::Short(w.as_bytes()));
    }
    let rvas: Vec<_> = sections.iter().map(|s| s.virtual_address).collect();
    assert_eq!(
        rvas,
        [
            0x1000, 0x2000, 0x3000, 0x4000, 0x5000, 0x6000, 0x7000, 0x8000
        ]
    );
    assert_eq!(
        sections[7].characteristics,
        IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ | IMAGE_SCN_MEM_DISCARDABLE
    );
    assert_eq!(
        (
            sections[2].size_of_raw_data,
            sections[2].pointer_to_raw_data
        ),
        (0, 0)
    );
    assert_eq!(sections[3].pointer_to_raw_data, 0x800);
    assert_eq!(b.len(), 0x400 + 7 * 0x200);
}

#[test]
fn base_relocations_cover_the_callers_site_and_the_tls_directory() {
    let (_, b) = image();
    let (_, opt, sections) = headers(&b);
    let dir = opt.data_directories[IMAGE_DIRECTORY_ENTRY_BASERELOC];
    // page 0x2000: one entry and the pad; the TLS page: four entries
    assert_eq!((dir.virtual_address, dir.size), (0x8000, 12 + 16));
    let tls = opt.data_directories[IMAGE_DIRECTORY_ENTRY_TLS].virtual_address;
    let table = &at_rva(&b, &sections, dir.virtual_address)[..dir.size as usize];
    let mut sites = Vec::new();
    let mut at = 0;
    while at < table.len() {
        let block = BaseRelocationBlock::parse(&table[at..]).unwrap();
        let entries = block.entry_count().unwrap() as usize;
        for i in 0..entries {
            let e = &table[at + BaseRelocationBlock::SIZE + 2 * i..];
            let r = BaseRelocation::from_u16(u16::from_le_bytes([e[0], e[1]]));
            if r.kind == IMAGE_REL_BASED_DIR64 {
                sites.push(block.virtual_address + u32::from(r.offset));
            } else {
                assert_eq!(r.kind, IMAGE_REL_BASED_ABSOLUTE);
            }
        }
        at += block.size_of_block as usize;
    }
    assert_eq!(sites, [DATA_SITE, tls, tls + 8, tls + 16, tls + 24]);
}

#[test]
fn imports_resolve_through_the_iat_slot_the_stub_jumps_through() {
    let (layout, b) = image();
    let (_, opt, sections) = headers(&b);
    let imp = opt.data_directories[IMAGE_DIRECTORY_ENTRY_IMPORT];
    assert_eq!((imp.virtual_address, imp.size), (0x7000, 40));
    let d = ImportDescriptor::parse(at_rva(&b, &sections, imp.virtual_address)).unwrap();
    assert_eq!(&at_rva(&b, &sections, d.name)[..13], b"KERNEL32.dll\0");
    let slot = layout.iat_slot_va(0, 0).unwrap();
    assert_eq!(u64::from(d.first_thunk) + IMAGE_BASE, slot);
    let iat = opt.data_directories[IMAGE_DIRECTORY_ENTRY_IAT];
    assert_eq!((iat.virtual_address, iat.size), (d.first_thunk, 16));
    let thunk = u64::from_le_bytes(
        at_rva(&b, &sections, d.first_thunk)[..8]
            .try_into()
            .unwrap(),
    );
    let Some(ImportThunk64::HintName(hn)) = ImportThunk64::from_u64(thunk) else {
        panic!("{thunk:#x}")
    };
    assert_eq!(
        HintName::parse(at_rva(&b, &sections, hn)).unwrap().name,
        b"ExitProcess"
    );
    let stub = &at_rva(&b, &sections, 0x1000 + STUB_AT as u32)[..6];
    let field_end = layout.section_va(0).unwrap() + STUB_AT as u64 + 6;
    assert_eq!(stub[..2], [0xff, 0x25]);
    assert_eq!(stub[2..], rel32(field_end, slot));
}

#[test]
fn tls_and_exception_directories_point_at_their_sections() {
    let (layout, b) = image();
    let (_, opt, sections) = headers(&b);
    let tls = opt.data_directories[IMAGE_DIRECTORY_ENTRY_TLS];
    assert_eq!(tls.size, 40);
    let dir = TlsDirectory64::parse(at_rva(&b, &sections, tls.virtual_address)).unwrap();
    assert_eq!(dir.start_address_of_raw_data, IMAGE_BASE + 0x4000);
    assert_eq!(dir.end_address_of_raw_data, IMAGE_BASE + 0x4008);
    assert_eq!(dir.size_of_zero_fill, 8);
    assert_eq!(dir.characteristics, IMAGE_SCN_ALIGN_8BYTES);
    assert_eq!(Some(dir.address_of_index), layout.tls_index_va());
    assert_eq!(dir.address_of_call_backs + 8, dir.address_of_index);
    let callbacks = at_rva(
        &b,
        &sections,
        (dir.address_of_call_backs - IMAGE_BASE) as u32,
    );
    assert_eq!(callbacks[..12], [0; 12]);
    assert_eq!(at_rva(&b, &sections, 0x4000)[..8], 42u64.to_le_bytes());
    let pdata = opt.data_directories[IMAGE_DIRECTORY_ENTRY_EXCEPTION];
    assert_eq!((pdata.virtual_address, pdata.size), (0x5000, 12));
    let main = at_rva(&b, &sections, 0x1000);
    assert_eq!(
        main[6..10],
        rel32(layout.section_va(0).unwrap() + 10, dir.address_of_index)
    );
}

#[test]
fn refuses_shapes_and_bytes_that_disagree() {
    let bad = |f: fn(&mut PeShape)| {
        let mut s = shape();
        f(&mut s);
        PeLayout::new(s).unwrap_err()
    };
    assert_eq!(
        bad(|s| s.sections[0].name = ".textlong"),
        PeImageError::BadName { index: 0 }
    );
    assert_eq!(
        bad(|s| s.sections[2].file_size = 1),
        PeImageError::BadSize { index: 2 }
    );
    assert_eq!(
        bad(|s| s.sections[1].virtual_size = 8),
        PeImageError::BadSize { index: 1 }
    );
    assert_eq!(
        bad(|s| s.sections[5].virtual_size = 0),
        PeImageError::BadSize { index: 5 }
    );
    assert_eq!(bad(|s| s.exception = Some(6)), PeImageError::BadIndex);
    assert_eq!(
        bad(|s| s.tls.as_mut().unwrap().align = 3),
        PeImageError::BadIndex
    );
    let layout = PeLayout::new(shape()).unwrap();
    let text = vec![0u8; TEXT_LEN as usize];
    let va0 = layout.section_va(0).unwrap();
    let short: [&[u8]; 6] = [&text, &[0; 15], &[], &[0; 8], &[0; 12], &[0; 8]];
    assert_eq!(
        write_pe(&layout, &short, &[DATA_SITE], va0),
        Err(PeImageError::WrongBytes { index: 1 })
    );
    let ok: [&[u8]; 6] = [&text, &[0; 16], &[], &[0; 8], &[0; 12], &[0; 8]];
    assert_eq!(
        write_pe(&layout, &ok, &[DATA_SITE], layout.section_va(1).unwrap()),
        Err(PeImageError::BadEntry)
    );
    assert_eq!(
        write_pe(&layout, &ok, &[], va0),
        Err(PeImageError::BaseRelocs)
    );
    // the field runs past `.data`'s 16 bytes; `.bss` has no file bytes
    for rva in [DATA_SITE + 9, 0x3000] {
        assert_eq!(
            write_pe(&layout, &ok, &[rva], va0),
            Err(PeImageError::BadRelocSite { rva })
        );
    }
    let mut s = shape();
    s.imports[0].symbols[0] = "Exit\0".into();
    let nul = PeLayout::new(s).unwrap();
    assert_eq!(
        write_pe(&nul, &ok, &[DATA_SITE], nul.section_va(0).unwrap()),
        Err(PeImageError::Write(WriteError::BadName))
    );
    assert_eq!(layout.section_va(5).map(|v| v - IMAGE_BASE), Some(0x6000));
    // the tables section is the writer's, not one of the shape's
    assert_eq!(layout.section_va(6), None);
}

#[test]
fn an_image_without_imports_tls_or_addresses_has_no_tables_or_reloc_section() {
    let shape = PeShape {
        sections: vec![sec(".text", 1, 1, CODE)],
        imports: vec![],
        tls: None,
        exception: None,
        base_relocs: false,
    };
    let layout = PeLayout::new(shape).unwrap();
    assert_eq!(layout.tls_index_va(), None);
    assert_eq!(layout.iat_slot_va(0, 0), None);
    let va0 = layout.section_va(0).unwrap();
    assert_eq!(
        write_pe(&layout, &[&[0xc3]], &[0x1000], va0),
        Err(PeImageError::BaseRelocs)
    );
    let b = write_pe(&layout, &[&[0xc3]], &[], va0).unwrap();
    let (file, opt, _) = headers(&b);
    assert_eq!(file.number_of_sections, 1);
    assert!(opt.data_directories.iter().all(|d| d.is_empty()));
    assert_eq!(opt.size_of_image, 0x2000);
}
