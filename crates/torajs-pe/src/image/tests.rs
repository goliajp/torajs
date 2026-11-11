use super::*;
use crate::*;

fn optional() -> OptionalHeader64 {
    let mut b = [0u8; OptionalHeader64::SIZE];
    b[..2].copy_from_slice(&IMAGE_NT_OPTIONAL_HDR64_MAGIC.to_le_bytes());
    b[108..112].copy_from_slice(&16u32.to_le_bytes());
    OptionalHeader64::parse(&b).unwrap()
}

fn file(sections: u16, opt: usize) -> CoffFileHeader {
    CoffFileHeader {
        machine: IMAGE_FILE_MACHINE_AMD64,
        number_of_sections: sections,
        time_date_stamp: 0,
        pointer_to_symbol_table: 0,
        number_of_symbols: 0,
        size_of_optional_header: opt as u16,
        characteristics: IMAGE_FILE_EXECUTABLE_IMAGE,
    }
}

fn section(name: &[u8]) -> SectionHeader {
    let mut b = [0u8; SectionHeader::SIZE];
    b[..8].copy_from_slice(&SectionHeader::short_name(name).unwrap());
    SectionHeader::parse(&b).unwrap()
}

#[test]
fn aligns_up_to_powers_of_two() {
    assert_eq!(align_up(0, 0x200), Some(0));
    assert_eq!(align_up(1, 0x200), Some(0x200));
    assert_eq!(align_up(0x200, 0x200), Some(0x200));
    assert_eq!(align_up(0x1001, 0x1000), Some(0x2000));
    assert_eq!(align_up(5, 3), None);
    assert_eq!(align_up(5, 0), None);
    assert_eq!(align_up(u32::MAX, 2), None);
    assert_eq!(align_up(u32::MAX - 0xfff, 0x1000), Some(u32::MAX - 0xfff));
}

#[test]
fn headers_read_back() {
    let opt = optional();
    let sections = [section(b".text"), section(b".idata")];
    let f = file(2, opt.size());
    let len = headers_len(OptionalHeader64::SIZE, 2).unwrap();
    assert_eq!(len, 0x80 + 4 + 20 + 240 + 80);
    let mut out = [0xaau8; 0x200];
    assert_eq!(write_headers(&mut out, &f, &opt, &sections), Ok(len));
    assert_eq!(out[len], 0xaa);
    assert_eq!(DosHeader::parse(&out).unwrap().lfanew, PE_HEADER_OFFSET);
    assert_eq!(out[64..128], DOS_STUB);
    let at = coff_header_offset(&out).unwrap();
    assert_eq!(CoffFileHeader::parse(&out[at..]), Ok(f));
    assert_eq!(OptionalHeader64::parse(&out[at + 20..]), Ok(opt));
    let table = at + 20 + 240;
    assert_eq!(SectionHeader::parse(&out[table + 40..]), Ok(sections[1]));
}

#[test]
fn refuses_a_short_buffer_or_a_disagreeing_file_header() {
    let opt = optional();
    let sections = [section(b".text")];
    let mut out = [0u8; 0x200];
    let len = headers_len(opt.size(), 1).unwrap();
    let f = file(1, opt.size());
    assert_eq!(
        write_headers(&mut out[..len - 1], &f, &opt, &sections),
        Err(WriteError::BufferTooShort {
            need: len,
            got: len - 1
        })
    );
    assert_eq!(
        write_headers(&mut out, &file(2, opt.size()), &opt, &sections),
        Err(WriteError::SectionCount {
            declared: 2,
            actual: 1
        })
    );
    assert_eq!(
        write_headers(&mut out, &file(1, 224), &opt, &sections),
        Err(WriteError::OptionalHeaderSize {
            declared: 224,
            actual: 240
        })
    );
    let short = OptionalHeader64 {
        number_of_rva_and_sizes: 10,
        ..opt
    };
    assert_eq!(
        write_headers(&mut out, &file(1, short.size()), &short, &sections),
        Ok(headers_len(OptionalHeader64::FIXED_SIZE + 80, 1).unwrap())
    );
}

#[test]
fn headers_len_refuses_a_count_past_usize() {
    assert_eq!(headers_len(240, 0), Some(0x80 + 4 + 20 + 240));
    assert_eq!(headers_len(240, usize::MAX / 40 + 1), None);
    assert_eq!(headers_len(usize::MAX - 100, 0), None);
}
