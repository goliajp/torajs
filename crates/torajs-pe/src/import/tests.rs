use super::*;

#[test]
fn descriptor_round_trips() {
    let d = ImportDescriptor {
        original_first_thunk: 0x5040,
        time_date_stamp: 0,
        forwarder_chain: 0,
        name: 0x50a0,
        first_thunk: 0x2000,
    };
    let b = d.to_bytes();
    assert_eq!(b[12..16], [0xa0, 0x50, 0, 0]);
    assert_eq!(ImportDescriptor::parse(&b), Ok(d));
    assert!(!d.is_null());
    assert!(ImportDescriptor::parse(&[0; 20]).unwrap().is_null());
    assert_eq!(
        ImportDescriptor::parse(&b[..19]),
        Err(ParseError::Truncated { need: 20, got: 19 })
    );
}

#[test]
fn thunks_decode_both_forms() {
    assert_eq!(ImportThunk64::from_u64(0), None);
    let by_name = ImportThunk64::HintName(0x5060);
    assert_eq!(by_name.to_u64(), 0x5060);
    assert_eq!(ImportThunk64::from_u64(0x5060), Some(by_name));
    let by_ord = ImportThunk64::Ordinal(17);
    assert_eq!(by_ord.to_u64(), 0x8000_0000_0000_0011);
    assert_eq!(ImportThunk64::from_u64(0x8000_0000_0000_0011), Some(by_ord));
    assert_eq!(IMAGE_ORDINAL_FLAG64, 0x8000_0000_0000_0000);
    assert_eq!(ImportThunk64::SIZE, 8);
}

#[test]
fn hint_name_pads_to_even() {
    let mut out = [0xaa; 16];
    let odd = HintName {
        hint: 0x0611,
        name: b"WriteFile",
    };
    // 2 + 9 + 1 = 12, already even
    assert_eq!(odd.size(), 12);
    assert_eq!(odd.write(&mut out), Some(12));
    assert_eq!(&out[..12], b"\x11\x06WriteFile\0");
    assert_eq!(out[12], 0xaa);
    assert_eq!(HintName::parse(&out[..12]), Ok(odd));

    let even = HintName {
        hint: 1,
        name: b"ExitProcess",
    };
    // 2 + 11 + 1 = 14
    assert_eq!(even.size(), 14);
    let pad = HintName {
        hint: 1,
        name: b"Sleep",
    };
    // 2 + 5 + 1 = 8
    assert_eq!(pad.size(), 8);
    let one = HintName {
        hint: 1,
        name: b"ab",
    };
    // 2 + 2 + 1 = 5, padded to 6
    assert_eq!(one.size(), 6);
    assert_eq!(one.write(&mut out), Some(6));
    assert_eq!(&out[..6], b"\x01\0ab\0\0");

    assert_eq!(odd.write(&mut out[..11]), None);
    let bad = HintName {
        hint: 0,
        name: b"a\0b",
    };
    assert_eq!(bad.write(&mut out), None);
    assert_eq!(HintName::parse(b"\0\0abc"), Err(ParseError::Unterminated));
    assert_eq!(
        HintName::parse(b"\0\0"),
        Err(ParseError::Truncated { need: 3, got: 2 })
    );
}
