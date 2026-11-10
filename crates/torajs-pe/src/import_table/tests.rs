use super::*;

const K32: &[&[u8]] = &[b"ExitProcess", b"GetStdHandle", b"WriteFile"];
const NTDLL: &[&[u8]] = &[b"RtlCaptureContext"];
const DLLS: &[ImportDll] = &[
    ImportDll::new(b"KERNEL32.dll", K32),
    ImportDll::new(b"ntdll.dll", NTDLL),
];

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

#[test]
fn offsets_follow_the_table_order() {
    let t = ImportTables::new(DLLS);
    assert_eq!(t.directory_size(), 60);
    assert_eq!(t.ilt_offset(), 64);
    assert_eq!(t.iat_size(), 6 * 8);
    assert_eq!(t.iat_offset(), 64 + 48);
    assert_eq!(t.slot_offset(0, 0), Some(112));
    assert_eq!(t.slot_offset(0, 2), Some(128));
    assert_eq!(t.slot_offset(1, 0), Some(144));
    assert_eq!(t.slot_offset(0, 3), None);
    assert_eq!(t.slot_offset(2, 0), None);
    // hint/name: 2 + 11 + 1 = 14, 2 + 12 + 1 -> 16, 2 + 9 + 1 = 12, 2 + 17 + 1 = 20
    // dll names: 13 -> 14, 10
    assert_eq!(t.size(), 160 + 14 + 16 + 12 + 20 + 14 + 10);
}

#[test]
fn writes_tables_the_loader_walks() {
    let t = ImportTables::new(DLLS);
    let rva = 0x5000;
    let mut out = [0xccu8; 512];
    assert_eq!(t.write(&mut out, rva), Ok(t.size()));
    let d0 = ImportDescriptor::parse(&out).unwrap();
    let d1 = ImportDescriptor::parse(&out[20..]).unwrap();
    assert!(ImportDescriptor::parse(&out[40..]).unwrap().is_null());
    assert_eq!(
        (d0.original_first_thunk, d0.first_thunk),
        (rva + 64, rva + 112)
    );
    assert_eq!(
        (d1.original_first_thunk, d1.first_thunk),
        (rva + 96, rva + 144)
    );
    let dll = |r: u32| &out[(r - rva) as usize..(r - rva) as usize + 12];
    assert_eq!(dll(d0.name), b"KERNEL32.dll");
    assert_eq!(&dll(d1.name)[..10], b"ntdll.dll\0");
    for (i, sym) in K32.iter().enumerate() {
        let ilt = u64_at(&out, 64 + 8 * i);
        assert_eq!(u64_at(&out, 112 + 8 * i), ilt);
        let ImportThunk64::HintName(r) = ImportThunk64::from_u64(ilt).unwrap() else {
            panic!("by ordinal")
        };
        let hn = HintName::parse(&out[(r - rva) as usize..]).unwrap();
        assert_eq!((hn.hint, hn.name), (0, *sym));
    }
    assert_eq!(u64_at(&out, 64 + 24), 0);
    assert_eq!(u64_at(&out, 112 + 24), 0);
    assert_eq!(out[t.size()], 0xcc);
}

#[test]
fn refuses_bad_names_short_buffers_and_far_addresses() {
    let t = ImportTables::new(DLLS);
    let mut out = [0u8; 512];
    let size = t.size();
    assert_eq!(
        t.write(&mut out[..size - 1], 0x1000),
        Err(WriteError::BufferTooShort {
            need: size,
            got: size - 1
        })
    );
    assert_eq!(t.write(&mut out, 0x7fff_fff0), Err(WriteError::Overflow));
    assert_eq!(t.write(&mut out, u32::MAX - 8), Err(WriteError::Overflow));
    let nul = [ImportDll::new(b"a\0b", K32)];
    assert_eq!(
        ImportTables::new(&nul).write(&mut out, 0x1000),
        Err(WriteError::BadName)
    );
    let empty = [ImportDll::new(b"x.dll", &[b""])];
    assert_eq!(
        ImportTables::new(&empty).write(&mut out, 0x1000),
        Err(WriteError::BadName)
    );
    let nul_symbol = [ImportDll::new(b"x.dll", &[b"Exit\0"])];
    assert_eq!(
        ImportTables::new(&nul_symbol).write(&mut out, 0x1000),
        Err(WriteError::BadName)
    );
}

#[test]
fn no_dlls_is_the_zero_descriptor_alone() {
    let t = ImportTables::new(&[]);
    assert_eq!((t.directory_size(), t.iat_size(), t.size()), (20, 0, 24));
    let mut out = [0xffu8; 24];
    assert_eq!(t.write(&mut out, 0x1000), Ok(24));
    assert_eq!(out, [0; 24]);
}
