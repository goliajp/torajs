//! A `.lib` from `llvm-lib` (two objects, one with a long member name)
//! and an import library from `llvm-lib /def` (short import objects),
//! read the way `llvm-ar` / `llvm-nm --print-armap` read them.

mod common;
#[path = "data/archive.rs"]
mod data;

use torajs_pe::*;

fn collect<'a, const N: usize>(ar: &'a [u8]) -> [Member<'a>; N] {
    let mut it = members(ar).unwrap();
    let all = core::array::from_fn(|_| it.next().unwrap().unwrap());
    assert!(it.next().is_none());
    all
}

#[test]
fn library_matches_llvm_ar_and_nm() {
    let mut ar = [0u8; data::LIB_LEN];
    common::fill(&mut ar, data::LIB);
    let m: [Member<'_>; 5] = collect(&ar);
    assert_eq!(m[0].header.name(), Ok(MemberName::Linker));
    assert_eq!(m[1].header.name(), Ok(MemberName::Linker));
    assert_eq!(m[2].header.name(), Ok(MemberName::LongNames));
    assert_eq!((m[3].offset, m[4].offset), (0x19a, 0x2e6));
    assert_eq!((m[3].data.len(), m[4].data.len()), (271, 882));
    assert_eq!(&m[3].header.mode, b"644     ");
    assert_eq!(m[3].header.to_bytes()[..], ar[0x19a..0x19a + 60]);

    let Ok(MemberName::Long(at)) = m[3].header.name() else {
        panic!("the first object has a long name");
    };
    assert_eq!(
        long_member_name(m[2].data, at),
        Ok(&b"an_object_with_a_long_name.obj"[..])
    );
    assert_eq!(m[4].header.name(), Ok(MemberName::Short(b"ref.obj")));
    let obj = CoffFileHeader::parse(m[4].data).unwrap();
    assert_eq!(
        (obj.machine, obj.number_of_sections),
        (IMAGE_FILE_MACHINE_AMD64, 6)
    );

    let first = FirstLinkerMember::parse(m[0].data).unwrap();
    let mut syms = [(&b""[..], 0u32); 7];
    assert_eq!(first.symbols().len(), 7);
    for (slot, s) in syms.iter_mut().zip(first.symbols()) {
        *slot = s;
    }
    syms.sort();
    let expect: [(&[u8], u32); 7] = [
        (b".weak.weakfn.default.main", 0x2e6),
        (b"counter", 0x2e6),
        (b"inl", 0x2e6),
        (b"main", 0x2e6),
        (b"other", 0x19a),
        (b"tlsvar", 0x2e6),
        (b"weakfn", 0x2e6),
    ];
    assert_eq!(syms, expect);

    let second = SecondLinkerMember::parse(m[1].data).unwrap();
    assert_eq!((second.member_count(), second.len()), (2, 7));
    for ((name, index), (want, offset)) in second.symbols().zip(expect) {
        assert_eq!(name, want, "the second member is sorted by name");
        assert_eq!(second.member_offset(index as u16), Some(offset));
    }
}

#[test]
fn import_library_matches_llvm_readobj() {
    let mut ar = [0u8; data::IMPORT_LIB_LEN];
    common::fill(&mut ar, data::IMPORT_LIB);
    let m: [Member<'_>; 7] = collect(&ar);
    assert_eq!(m[0].header.name(), Ok(MemberName::Linker));
    assert_eq!(m[1].header.name(), Ok(MemberName::Linker));
    for member in &m[2..] {
        assert_eq!(member.header.name(), Ok(MemberName::Short(b"kernel32.dll")));
    }
    for member in &m[2..5] {
        assert!(!ImportObjectHeader::has_signature(member.data));
        let obj = CoffFileHeader::parse(member.data).unwrap();
        assert_eq!(obj.machine, IMAGE_FILE_MACHINE_AMD64);
    }
    let names: [(&[u8], usize); 2] = [(b"ExitProcess", 45), (b"WriteFile", 43)];
    for (member, (name, len)) in m[5..].iter().zip(names) {
        assert_eq!(member.data.len(), len);
        let h = ImportObjectHeader::parse(member.data).unwrap();
        assert_eq!((h.version, h.machine), (0, IMAGE_FILE_MACHINE_AMD64));
        assert_eq!(h.size_of_data as usize, len - ImportObjectHeader::SIZE);
        assert_eq!(
            (h.kind(), h.name_type()),
            (IMPORT_OBJECT_CODE, IMPORT_OBJECT_NAME)
        );
        assert_eq!(h.to_bytes()[..], member.data[..20]);
        let rest = &member.data[20..];
        assert_eq!(&rest[..name.len()], name);
        assert_eq!(&rest[name.len()..], b"\0kernel32.dll\0");
    }

    let second = SecondLinkerMember::parse(m[1].data).unwrap();
    assert_eq!((second.member_count(), second.len()), (5, 7));
    let mut found = 0;
    for (name, index) in second.symbols() {
        let offset = second.member_offset(index as u16).unwrap();
        if name == b"__imp_WriteFile" || name == b"WriteFile" {
            assert_eq!(offset, m[6].offset);
            found += 1;
        }
    }
    assert_eq!(found, 2);
}
