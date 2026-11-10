use super::*;
use crate::file_header::IMAGE_FILE_MACHINE_AMD64;

struct Out {
    b: [u8; 512],
    n: usize,
}

impl Out {
    fn push(&mut self, bytes: &[u8]) {
        self.b[self.n..self.n + bytes.len()].copy_from_slice(bytes);
        self.n += bytes.len();
    }

    fn member(&mut self, name: [u8; 16], data: &[u8]) -> u32 {
        let at = self.n as u32;
        self.push(&MemberHeader::new(name, data.len() as u32).to_bytes());
        self.push(data);
        if data.len() % 2 == 1 {
            self.push(&[IMAGE_ARCHIVE_PAD]);
        }
        at
    }
}

const LONG: &[u8] = b"a_very_long_name.obj";
const A_AT: u32 = 258;
const B_AT: u32 = 322;

/// `!<arch>`, both linker members, the long names, member A (long
/// name, 3 bytes, defines `foo`) and member B (`b.obj`, defines `bar`).
fn sample() -> Out {
    let mut o = Out { b: [0; 512], n: 0 };
    o.push(&IMAGE_ARCHIVE_START);
    let mut first = [0u8; 20];
    first[..4].copy_from_slice(&2u32.to_be_bytes());
    first[4..8].copy_from_slice(&A_AT.to_be_bytes());
    first[8..12].copy_from_slice(&B_AT.to_be_bytes());
    first[12..].copy_from_slice(b"foo\0bar\0");
    assert_eq!(o.member(IMAGE_ARCHIVE_LINKER_MEMBER, &first), 8);
    let mut second = [0u8; 28];
    second[..4].copy_from_slice(&2u32.to_le_bytes());
    second[4..8].copy_from_slice(&A_AT.to_le_bytes());
    second[8..12].copy_from_slice(&B_AT.to_le_bytes());
    second[12..16].copy_from_slice(&2u32.to_le_bytes());
    second[16..20].copy_from_slice(&[2, 0, 1, 0]);
    second[20..].copy_from_slice(b"bar\0foo\0");
    assert_eq!(o.member(IMAGE_ARCHIVE_LINKER_MEMBER, &second), 88);
    let mut long = [0u8; 21];
    long[..20].copy_from_slice(LONG);
    assert_eq!(o.member(IMAGE_ARCHIVE_LONGNAMES_MEMBER, &long), 176);
    assert_eq!(o.member(MemberHeader::long_name(0), b"AAA"), A_AT);
    let b = MemberHeader::short_name(b"b.obj").unwrap();
    assert_eq!(o.member(b, b"BBBB"), B_AT);
    o
}

#[test]
fn header_round_trips() {
    let h = MemberHeader::new(MemberHeader::short_name(b"x.obj").unwrap(), 1234);
    let b = h.to_bytes();
    assert_eq!(&b[..16], b"x.obj/          ");
    assert_eq!(&b[16..28], b"0           ");
    assert_eq!(&b[28..40], &[b' '; 12]);
    assert_eq!(&b[40..48], b"0       ");
    assert_eq!(&b[48..58], b"1234      ");
    assert_eq!(&b[58..], b"`\n");
    assert_eq!(MemberHeader::parse(&b), Ok(h));
    let mut bad = b;
    bad[59] = b' ';
    assert_eq!(MemberHeader::parse(&bad), Err(ParseError::BadMemberHeader));
    let mut bad = b;
    bad[49] = b'x';
    assert_eq!(MemberHeader::parse(&bad), Err(ParseError::BadMemberHeader));
    assert_eq!(
        MemberHeader::parse(&b[..59]),
        Err(ParseError::Truncated { need: 60, got: 59 })
    );
    let max = MemberHeader::new(IMAGE_ARCHIVE_LINKER_MEMBER, u32::MAX);
    assert_eq!(MemberHeader::parse(&max.to_bytes()), Ok(max));
}

#[test]
fn names_decode() {
    let name = |f: [u8; 16]| MemberHeader::new(f, 0);
    let h = name(IMAGE_ARCHIVE_LINKER_MEMBER);
    assert_eq!(h.name(), Ok(MemberName::Linker));
    let h = name(IMAGE_ARCHIVE_LONGNAMES_MEMBER);
    assert_eq!(h.name(), Ok(MemberName::LongNames));
    let h = name(MemberHeader::long_name(4_294_967_295));
    assert_eq!(h.name(), Ok(MemberName::Long(u32::MAX)));
    let h = name(MemberHeader::short_name(b"123456789012345").unwrap());
    assert_eq!(h.name(), Ok(MemberName::Short(b"123456789012345")));
    let h = name(*b"/<ECSYMBOLS>/   ");
    assert_eq!(h.name(), Ok(MemberName::Reserved(b"/<ECSYMBOLS>/")));
    let h = name(*b"/12x            ");
    assert_eq!(h.name(), Err(ParseError::BadLongName));
    assert_eq!(MemberHeader::short_name(b"1234567890123456"), None);
    assert_eq!(MemberHeader::short_name(b"a/b"), None);
    assert_eq!(MemberHeader::short_name(b""), None);
}

#[test]
fn member_offsets_past_u32_are_errors() {
    assert_eq!(member_offset(0xffff_ffff), Ok(u32::MAX));
    #[cfg(target_pointer_width = "64")]
    assert_eq!(
        member_offset(0x1_0000_0000),
        Err(ParseError::MemberOffsetOverflow)
    );
}

#[test]
fn walks_members_and_linker_tables() {
    let o = sample();
    let ar = &o.b[..o.n];
    let all: [Member<'_>; 5] = {
        let mut it = members(ar).unwrap();
        let m = core::array::from_fn(|_| it.next().unwrap().unwrap());
        assert!(it.next().is_none());
        m
    };
    assert_eq!(all[3].offset, A_AT);
    assert_eq!(all[3].data, b"AAA");
    assert_eq!(all[4].data, b"BBBB");
    assert_eq!(all[4].header.name(), Ok(MemberName::Short(b"b.obj")));
    let Ok(MemberName::Long(at)) = all[3].header.name() else {
        panic!("member A has a long name");
    };
    assert_eq!(long_member_name(all[2].data, at), Ok(LONG));
    assert_eq!(
        long_member_name(all[2].data, 21),
        Err(ParseError::BadStringOffset(21))
    );
    assert_eq!(long_member_name(b"ab", 0), Err(ParseError::Unterminated));

    let first = FirstLinkerMember::parse(all[0].data).unwrap();
    assert_eq!(first.len(), 2);
    let mut s = first.symbols();
    assert_eq!(s.len(), 2);
    assert_eq!(s.next(), Some((&b"foo"[..], A_AT)));
    assert_eq!(s.next(), Some((&b"bar"[..], B_AT)));
    assert_eq!(s.next(), None);

    let second = SecondLinkerMember::parse(all[1].data).unwrap();
    assert_eq!((second.member_count(), second.len()), (2, 2));
    let mut s = second.symbols();
    assert_eq!(s.next(), Some((&b"bar"[..], 2)));
    assert_eq!(s.next(), Some((&b"foo"[..], 1)));
    assert_eq!(second.member_offset(2), Some(B_AT));
    assert_eq!(second.member_offset(0), None);
    assert_eq!(second.member_offset(3), None);
}

#[test]
fn rejects_malformed_archives() {
    assert_eq!(
        members(b"!<arch>").err(),
        Some(ParseError::Truncated { need: 8, got: 7 })
    );
    assert_eq!(
        members(b"!<arch>\r").err(),
        Some(ParseError::BadArchiveMagic)
    );
    let o = sample();
    // cut inside member B's data
    let mut it = members(&o.b[..o.n - 1]).unwrap();
    assert!(it.by_ref().take(4).all(|m| m.is_ok()));
    assert_eq!(
        it.next(),
        Some(Err(ParseError::Truncated { need: 64, got: 63 }))
    );
    assert_eq!(it.next(), None);

    // two symbols claimed, one name present
    let mut first = [0u8; 16];
    first[..4].copy_from_slice(&2u32.to_be_bytes());
    first[12..].copy_from_slice(b"foo\0");
    assert_eq!(
        FirstLinkerMember::parse(&first),
        Err(ParseError::BadLinkerMember)
    );
    assert_eq!(
        FirstLinkerMember::parse(&[0, 0, 1]),
        Err(ParseError::BadLinkerMember)
    );
    let huge = u32::MAX.to_le_bytes();
    assert_eq!(
        SecondLinkerMember::parse(&huge),
        Err(ParseError::BadLinkerMember)
    );
    assert!(FirstLinkerMember::parse(&[0; 4]).unwrap().is_empty());
}

#[test]
fn import_object_header_round_trips() {
    let h = ImportObjectHeader {
        version: 0,
        machine: IMAGE_FILE_MACHINE_AMD64,
        time_date_stamp: 0,
        size_of_data: 23,
        ordinal_or_hint: 0x611,
        flags: ImportObjectHeader::flags_of(IMPORT_OBJECT_CODE, IMPORT_OBJECT_NAME),
    };
    let b = h.to_bytes();
    assert_eq!(b[..8], [0, 0, 0xff, 0xff, 0, 0, 0x64, 0x86]);
    assert_eq!(b[18..], [0x04, 0]);
    assert_eq!(ImportObjectHeader::parse(&b), Ok(h));
    assert_eq!(
        (h.kind(), h.name_type()),
        (IMPORT_OBJECT_CODE, IMPORT_OBJECT_NAME)
    );
    let d = ImportObjectHeader::flags_of(IMPORT_OBJECT_DATA, IMPORT_OBJECT_NAME_EXPORTAS);
    assert_eq!(d, 0b10001);
    let mut bad = b;
    bad[2] = 0;
    assert_eq!(
        ImportObjectHeader::parse(&bad),
        Err(ParseError::BadImportObject)
    );
    assert!(!ImportObjectHeader::has_signature(&b[..3]));
    let consts = [
        (IMPORT_OBJECT_CONST, 2),
        (IMPORT_OBJECT_ORDINAL, 0),
        (IMPORT_OBJECT_NAME_NOPREFIX, 2),
        (IMPORT_OBJECT_NAME_UNDECORATE, 3),
    ];
    for (c, v) in consts {
        assert_eq!(c, v);
    }
}
