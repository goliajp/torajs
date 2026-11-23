//! The record format: round trips and malformed input.

mod common;

use common::TestArena;
use torajs_msg::record::{ErrorKind, ErrorRecord, Str, ViewKind, ViewLength};
use torajs_msg::{ReadError, Reader, Record, WriteError, Writer};

fn utf16(units: &[u16]) -> Vec<u8> {
    units.iter().flat_map(|u| u.to_ne_bytes()).collect()
}

/// Writes one record of every kind and returns the bytes with the
/// record count.
fn write_all(arena: &TestArena) -> (Vec<u8>, usize) {
    let u = utf16(&[0x3042, 0xd83d, 0xde00]);
    let mut w = Writer::new(arena).unwrap();
    w.undefined().unwrap();
    w.null().unwrap();
    w.boolean(true).unwrap();
    w.boolean(false).unwrap();
    w.number(-0.0).unwrap();
    w.number(f64::from_bits(0x7ff8_0000_0000_0001)).unwrap();
    w.bigint(true, &[1, u64::MAX]).unwrap();
    w.string(Str::Latin1(b"caf\xe9")).unwrap();
    w.string(Str::Utf16(&u)).unwrap();
    assert_eq!(w.object_begin().unwrap(), 0);
    assert_eq!(w.array_begin(7).unwrap(), 1);
    w.array_index(3).unwrap();
    assert_eq!(w.map_begin().unwrap(), 2);
    assert_eq!(w.set_begin().unwrap(), 3);
    w.end().unwrap();
    assert_eq!(w.date(1.5e12).unwrap(), 4);
    w.regexp(Str::Latin1(b"a+b"), Str::Latin1(b"gi")).unwrap();
    w.error(
        ErrorKind::RangeError,
        Str::Latin1(b""),
        Some(Str::Latin1(b"m")),
        None,
    )
    .unwrap();
    w.error(
        ErrorKind::DomException,
        Str::Latin1(b"DataCloneError"),
        None,
        Some(Str::Utf16(&u)),
    )
    .unwrap();
    w.boolean_object(true).unwrap();
    w.number_object(2.5).unwrap();
    w.string_object(Str::Latin1(b"s")).unwrap();
    w.array_buffer(&[1, 2, 3], None).unwrap();
    w.array_buffer(&[9], Some(16)).unwrap();
    w.view_begin(ViewKind::Float64Array).unwrap();
    w.back_ref(13).unwrap();
    w.view_end(8, ViewLength::Tracking).unwrap();
    w.view_begin(ViewKind::DataView).unwrap();
    w.view_end(0, ViewLength::Fixed(3)).unwrap();
    w.blob(Str::Latin1(b"text/plain"), b"hi").unwrap();
    assert_eq!(
        w.file(Str::Latin1(b""), b"", Str::Utf16(&u), -1.0).unwrap(),
        16
    );
    w.back_ref(0).unwrap();
    w.end().unwrap();
    let n = 33;
    (w.as_bytes().to_vec(), n)
}

fn read_all(bytes: &[u8], entries: u32) -> Result<Vec<Record<'_>>, ReadError> {
    let mut r = Reader::new(bytes, entries);
    let mut out = Vec::new();
    while let Some(rec) = r.next()? {
        out.push(rec);
    }
    Ok(out)
}

#[test]
fn every_record_round_trips() {
    let arena = TestArena::default();
    let (bytes, n) = write_all(&arena);
    let recs = read_all(&bytes, 0).unwrap();
    assert_eq!(recs.len(), n);
    let u = utf16(&[0x3042, 0xd83d, 0xde00]);

    assert_eq!(recs[0], Record::Undefined);
    assert_eq!(recs[1], Record::Null);
    assert_eq!(recs[2], Record::Bool(true));
    assert_eq!(recs[3], Record::Bool(false));
    let Record::Number(z) = recs[4] else { panic!() };
    assert_eq!(z.to_bits(), (-0.0f64).to_bits());
    let Record::Number(nan) = recs[5] else {
        panic!()
    };
    assert_eq!(nan.to_bits(), 0x7ff8_0000_0000_0001);
    let Record::BigInt { negative, limbs } = recs[6] else {
        panic!()
    };
    assert!(negative);
    assert_eq!(limbs.iter().collect::<Vec<_>>(), [1, u64::MAX]);
    assert_eq!(recs[7], Record::String(Str::Latin1(b"caf\xe9")));
    let Record::String(s) = recs[8] else { panic!() };
    assert_eq!(s.len(), 3);
    assert_eq!(
        s.utf16_units().collect::<Vec<_>>(),
        [0x3042, 0xd83d, 0xde00]
    );
    assert_eq!(recs[9], Record::Object);
    assert_eq!(recs[10], Record::Array { length: 7 });
    assert_eq!(recs[11], Record::ArrayIndex(3));
    assert_eq!(recs[12], Record::Map);
    assert_eq!(recs[13], Record::Set);
    assert_eq!(recs[14], Record::End);
    assert_eq!(recs[15], Record::Date(1.5e12));
    assert_eq!(
        recs[16],
        Record::RegExp {
            source: Str::Latin1(b"a+b"),
            flags: Str::Latin1(b"gi")
        }
    );
    assert_eq!(
        recs[17],
        Record::Error(ErrorRecord {
            kind: ErrorKind::RangeError,
            dom_name: None,
            message: Some(Str::Latin1(b"m")),
            stack: None,
        })
    );
    assert_eq!(
        recs[18],
        Record::Error(ErrorRecord {
            kind: ErrorKind::DomException,
            dom_name: Some(Str::Latin1(b"DataCloneError")),
            message: None,
            stack: Some(Str::Utf16(&u)),
        })
    );
    assert_eq!(recs[19], Record::BooleanObject(true));
    assert_eq!(recs[20], Record::NumberObject(2.5));
    assert_eq!(recs[21], Record::StringObject(Str::Latin1(b"s")));
    assert_eq!(
        recs[22],
        Record::ArrayBuffer {
            bytes: &[1, 2, 3],
            max_byte_length: None
        }
    );
    assert_eq!(
        recs[23],
        Record::ArrayBuffer {
            bytes: &[9],
            max_byte_length: Some(16)
        }
    );
    assert_eq!(recs[24], Record::ViewBegin(ViewKind::Float64Array));
    assert_eq!(recs[25], Record::BackRef(13));
    assert_eq!(
        recs[26],
        Record::ViewEnd {
            byte_offset: 8,
            length: ViewLength::Tracking
        }
    );
    assert_eq!(recs[27], Record::ViewBegin(ViewKind::DataView));
    assert_eq!(
        recs[28],
        Record::ViewEnd {
            byte_offset: 0,
            length: ViewLength::Fixed(3)
        }
    );
    assert_eq!(
        recs[29],
        Record::Blob {
            mime: Str::Latin1(b"text/plain"),
            bytes: b"hi"
        }
    );
    assert_eq!(
        recs[30],
        Record::File {
            mime: Str::Latin1(b""),
            bytes: b"",
            name: Str::Utf16(&u),
            last_modified: -1.0
        }
    );
    assert_eq!(recs[31], Record::BackRef(0));
    assert_eq!(recs[32], Record::End);
}

#[test]
fn object_numbers_agree_between_writer_and_reader() {
    let arena = TestArena::default();
    let (bytes, _) = write_all(&arena);
    let mut r = Reader::new(&bytes, 0);
    while r.next().unwrap().is_some() {}
    assert_eq!(r.objects(), 17);
}

#[test]
fn every_cut_inside_a_record_reports_truncation() {
    let arena = TestArena::default();
    let (bytes, _) = write_all(&arena);
    // record boundaries, from a full read
    let mut bounds = vec![0];
    let mut r = Reader::new(&bytes, 0);
    while r.next().unwrap().is_some() {
        bounds.push(r.position());
    }
    let mut cuts_inside = 0;
    for cut in 0..bytes.len() {
        let res = read_all(&bytes[..cut], 0);
        match bounds.binary_search(&cut) {
            Ok(i) => assert_eq!(res.unwrap().len(), i, "cut at boundary {cut}"),
            Err(i) => {
                cuts_inside += 1;
                assert_eq!(
                    res,
                    Err(ReadError::Truncated { at: bounds[i - 1] }),
                    "cut at {cut}"
                );
            }
        }
    }
    assert!(cuts_inside > 200);
}

#[test]
fn malformed_fields_are_rejected() {
    let cases: &[(&[u8], ReadError)] = &[
        (&[0], ReadError::UnknownTag { at: 0, tag: 0 }),
        (&[1, 99], ReadError::UnknownTag { at: 1, tag: 99 }),
        // string encoding 2
        (&[7, 2, 0, 0, 0, 0], ReadError::BadField { at: 0 }),
        // BigInt sign byte 2
        (&[6, 2, 0, 0, 0, 0], ReadError::BadField { at: 0 }),
        // error kind 8
        (&[16, 8, 0, 0], ReadError::BadField { at: 0 }),
        // view kind 13
        (&[21, 13], ReadError::BadField { at: 0 }),
        // Boolean object holding 2
        (&[17, 2], ReadError::BadField { at: 0 }),
    ];
    for (bytes, err) in cases {
        assert_eq!(read_all(bytes, 0), Err(*err), "{bytes:?}");
    }
}

#[test]
fn lengths_beyond_the_input_are_truncation_not_overreads() {
    let mut huge_str = vec![7, 1];
    huge_str.extend(u32::MAX.to_ne_bytes());
    assert_eq!(read_all(&huge_str, 0), Err(ReadError::Truncated { at: 0 }));
    let mut huge_buf = vec![20];
    huge_buf.extend(u64::MAX.to_ne_bytes());
    huge_buf.push(0);
    assert_eq!(read_all(&huge_buf, 0), Err(ReadError::Truncated { at: 0 }));
    let mut huge_limbs = vec![6, 0];
    huge_limbs.extend(u32::MAX.to_ne_bytes());
    assert_eq!(
        read_all(&huge_limbs, 0),
        Err(ReadError::Truncated { at: 0 })
    );
}

#[test]
fn max_byte_length_below_byte_length_is_rejected() {
    let arena = TestArena::default();
    let mut w = Writer::new(&arena).unwrap();
    assert_eq!(
        w.array_buffer(&[1, 2, 3, 4], Some(2)),
        Err(WriteError::MaxBelowLength)
    );
    assert!(w.as_bytes().is_empty());
    w.array_buffer(&[1, 2, 3, 4], Some(4)).unwrap();
    let mut forged = w.as_bytes().to_vec();
    // the maximum follows the tag, the length and the flag byte
    forged[10..18].copy_from_slice(&2u64.to_ne_bytes());
    assert_eq!(read_all(&forged, 0), Err(ReadError::BadField { at: 0 }));
}

#[test]
fn references_out_of_range_are_rejected() {
    let arena = TestArena::default();
    let mut w = Writer::new(&arena).unwrap();
    assert_eq!(w.back_ref(0), Err(WriteError::BadBackRef));
    w.object_begin().unwrap();
    w.back_ref(0).unwrap();
    w.transfer(5).unwrap();
    w.back_ref(1).unwrap();
    let bytes = w.as_bytes().to_vec();
    assert_eq!(read_all(&bytes, 5), Err(ReadError::BadTransfer { at: 6 }));
    let recs = read_all(&bytes, 6).unwrap();
    assert_eq!(recs[2], Record::Transfer(5));
    assert_eq!(recs[3], Record::BackRef(1));
    // a back reference to a number not yet assigned
    let forged = [25, 0, 0, 0, 0];
    assert_eq!(read_all(&forged, 0), Err(ReadError::BadBackRef { at: 0 }));
}

#[test]
fn odd_utf16_is_refused_by_the_writer() {
    let arena = TestArena::default();
    let mut w = Writer::new(&arena).unwrap();
    assert_eq!(w.string(Str::Utf16(&[1, 2, 3])), Err(WriteError::OddUtf16));
}

#[test]
fn growth_and_finish_free_every_block() {
    let arena = TestArena::default();
    {
        let mut w = Writer::new(&arena).unwrap();
        let big = vec![0xabu8; 10_000];
        for _ in 0..50 {
            w.array_buffer(&big, None).unwrap();
        }
        let records = w.finish().unwrap();
        assert_eq!(read_all(records.as_bytes(), 0).unwrap().len(), 50);
        assert_eq!(arena.live().0, 1);
        assert_eq!(arena.live().1 as usize, records.as_bytes().len());
    }
    assert_eq!(arena.live(), (0, 0));
    {
        let mut w = Writer::new(&arena).unwrap();
        w.string(Str::Latin1(&[b'x'; 300])).unwrap();
    }
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn arena_exhaustion_is_an_error_not_a_crash() {
    let arena = TestArena::failing_after(2);
    let mut w = Writer::new(&arena).unwrap();
    let big = vec![0u8; 1000];
    w.array_buffer(&big, None).unwrap();
    assert_eq!(
        w.array_buffer(&big, None).map(|_| ()),
        Err(WriteError::Alloc)
    );
    drop(w);
    assert_eq!(arena.live(), (0, 0));
    assert_eq!(
        Writer::new(&TestArena::failing_after(0)).map(|_| ()),
        Err(WriteError::Alloc)
    );
}
