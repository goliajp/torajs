use super::*;

fn text() -> SectionHeader {
    SectionHeader {
        name: SectionHeader::short_name(b".text").unwrap(),
        virtual_size: 0x1234,
        virtual_address: 0x1000,
        size_of_raw_data: 0x1400,
        pointer_to_raw_data: 0x400,
        pointer_to_relocations: 0,
        pointer_to_linenumbers: 0,
        number_of_relocations: 0,
        number_of_linenumbers: 0,
        characteristics: IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ,
    }
}

#[test]
fn round_trips() {
    let h = text();
    let b = h.to_bytes();
    assert_eq!(&b[..8], b".text\0\0\0");
    assert_eq!(b[36..], 0x6000_0020u32.to_le_bytes());
    assert_eq!(SectionHeader::parse(&b), Ok(h));
    assert_eq!(
        SectionHeader::parse(&b[..39]),
        Err(ParseError::Truncated { need: 40, got: 39 })
    );
}

#[test]
fn decodes_short_and_long_names() {
    let mut h = text();
    assert_eq!(h.name(), Ok(Name::Short(b".text")));
    h.name = SectionHeader::short_name(b".text$mn").unwrap();
    assert_eq!(h.name(), Ok(Name::Short(b".text$mn")));
    h.name = SectionHeader::long_name(4).unwrap();
    assert_eq!(&h.name, b"/4\0\0\0\0\0\0");
    assert_eq!(h.name(), Ok(Name::Long(4)));
    h.name = SectionHeader::long_name(9_999_999).unwrap();
    assert_eq!(h.name(), Ok(Name::Long(9_999_999)));
    assert_eq!(SectionHeader::long_name(10_000_000), None);
    h.name = *b"/12x\0\0\0\0";
    assert_eq!(h.name(), Err(ParseError::BadLongName));
    h.name = *b"/\0\0\0\0\0\0\0";
    assert_eq!(h.name(), Err(ParseError::BadLongName));
}

#[test]
fn alignment_field_decodes() {
    let aligns = [
        (IMAGE_SCN_ALIGN_1BYTES, 1),
        (IMAGE_SCN_ALIGN_2BYTES, 2),
        (IMAGE_SCN_ALIGN_4BYTES, 4),
        (IMAGE_SCN_ALIGN_8BYTES, 8),
        (IMAGE_SCN_ALIGN_16BYTES, 16),
        (IMAGE_SCN_ALIGN_32BYTES, 32),
        (IMAGE_SCN_ALIGN_64BYTES, 64),
        (IMAGE_SCN_ALIGN_128BYTES, 128),
        (IMAGE_SCN_ALIGN_256BYTES, 256),
        (IMAGE_SCN_ALIGN_512BYTES, 512),
        (IMAGE_SCN_ALIGN_1024BYTES, 1024),
        (IMAGE_SCN_ALIGN_2048BYTES, 2048),
        (IMAGE_SCN_ALIGN_4096BYTES, 4096),
        (IMAGE_SCN_ALIGN_8192BYTES, 8192),
    ];
    for (i, (flag, bytes)) in aligns.iter().enumerate() {
        assert_eq!(*flag, (i as u32 + 1) << 20);
        assert_eq!(section_alignment(flag | IMAGE_SCN_CNT_CODE), Some(*bytes));
        assert_eq!(alignment_characteristics(*bytes), Some(*flag));
    }
    assert_eq!(section_alignment(IMAGE_SCN_CNT_CODE), None);
    assert_eq!(section_alignment(IMAGE_SCN_ALIGN_MASK), None);
    assert_eq!(alignment_characteristics(0), None);
    assert_eq!(alignment_characteristics(24), None);
    assert_eq!(alignment_characteristics(16384), None);
    let mut h = text();
    h.characteristics |= IMAGE_SCN_ALIGN_16BYTES;
    assert_eq!(h.alignment(), Some(16));
}

#[test]
fn flags_match_the_specification() {
    let flags = [
        (IMAGE_SCN_TYPE_NO_PAD, 0x0000_0008),
        (IMAGE_SCN_CNT_CODE, 0x0000_0020),
        (IMAGE_SCN_CNT_INITIALIZED_DATA, 0x0000_0040),
        (IMAGE_SCN_CNT_UNINITIALIZED_DATA, 0x0000_0080),
        (IMAGE_SCN_LNK_OTHER, 0x0000_0100),
        (IMAGE_SCN_LNK_INFO, 0x0000_0200),
        (IMAGE_SCN_LNK_REMOVE, 0x0000_0800),
        (IMAGE_SCN_LNK_COMDAT, 0x0000_1000),
        (IMAGE_SCN_GPREL, 0x0000_8000),
        (IMAGE_SCN_LNK_NRELOC_OVFL, 0x0100_0000),
        (IMAGE_SCN_MEM_DISCARDABLE, 0x0200_0000),
        (IMAGE_SCN_MEM_NOT_CACHED, 0x0400_0000),
        (IMAGE_SCN_MEM_NOT_PAGED, 0x0800_0000),
        (IMAGE_SCN_MEM_SHARED, 0x1000_0000),
        (IMAGE_SCN_MEM_EXECUTE, 0x2000_0000),
        (IMAGE_SCN_MEM_READ, 0x4000_0000),
        (IMAGE_SCN_MEM_WRITE, 0x8000_0000),
    ];
    for (c, v) in flags {
        assert_eq!(c, v);
        assert_eq!(c & IMAGE_SCN_ALIGN_MASK, 0);
    }
}
