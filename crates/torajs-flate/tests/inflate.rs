//! Hand-built streams: the RFC 1951 block types, every malformed-code
//! error, sticky errors, and the state's memory contract.

#![allow(unsafe_code)]

mod common;

use common::{BitWriter, Decoder, fixture, flush_if, inflate_all, original};
use torajs_flate::cpu::CpuFeatures;
use torajs_flate::inflate::{Inflate, InflateError};
use torajs_flate::{Flush, Format};
use torajs_flate::{LayoutError, Status};

fn raw(data: &[u8]) -> Result<Vec<u8>, InflateError> {
    inflate_all(Format::Raw, data)
}

#[test]
fn stored_fixed_and_empty_blocks() {
    // RFC 1951 §3.2.4 stored block, final
    assert_eq!(
        raw(&[0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c']).unwrap(),
        b"abc"
    );
    // fixed block, as `printf 'hello\n' | gzip -n` carries it
    assert_eq!(
        raw(&[0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0xe7, 0x02, 0x00]).unwrap(),
        b"hello\n"
    );
    // empty final fixed block
    assert_eq!(raw(&[0x03, 0x00]).unwrap(), b"");
    // empty stored block, then a final fixed block
    assert_eq!(
        raw(&[0x00, 0x00, 0x00, 0xff, 0xff, 0x03, 0x00]).unwrap(),
        b""
    );
}

#[test]
fn fixed_block_match_overlapping_itself() {
    // 'a', then length 10 distance 1: "aaaaaaaaaaa"
    let mut w = BitWriter::default();
    w.bits(1, 1).bits(1, 2).fixed_sym(u32::from(b'a'));
    w.fixed_sym(264).code(0, 5).fixed_sym(256);
    assert_eq!(raw(&w.finish()).unwrap(), b"aaaaaaaaaaa");
}

/// A dynamic block whose literal/length code has two codes of length one
/// ('a' and end-of-block) and whose distance code is a single length-one
/// code, the incomplete shape RFC 1951 allows.
fn dynamic_minimal(litlen_lens: &[(u32, u32)]) -> Vec<u8> {
    let mut w = BitWriter::default();
    w.bits(1, 1)
        .bits(2, 2)
        .bits(0, 5)
        .bits(0, 5)
        .bits(18 - 4, 4);
    // precode: symbols 1 and 18, both length one (18 is order index 2,
    // 1 is order index 17); canonical codes: 1 -> 0, 18 -> 1
    for i in 0..18 {
        w.bits(if i == 2 || i == 17 { 1 } else { 0 }, 3);
    }
    let mut next = 0u32;
    for &(sym, len) in litlen_lens {
        assert_eq!(len, 1);
        let mut gap = sym - next;
        while gap >= 11 {
            let n = gap.min(138);
            w.code(1, 1).bits(n - 11, 7);
            gap -= n;
        }
        assert_eq!(gap, 0, "gaps below 11 are not needed by these tests");
        w.code(0, 1);
        next = sym + 1;
    }
    w.code(0, 1); // the one distance code
    w.code(0, 1) // 'a'
        .code(0, 1) // 'a'
        .code(1, 1); // end of block
    w.finish()
}

#[test]
fn dynamic_block_with_single_codes() {
    assert_eq!(raw(&dynamic_minimal(&[(97, 1), (256, 1)])).unwrap(), b"aa");
}

#[test]
fn malformed_streams_report_errors() {
    let e = |w: &BitWriter| raw(&w.finish()).unwrap_err();

    let mut w = BitWriter::default();
    w.bits(1, 1).bits(3, 2).bits(0, 13);
    assert_eq!(e(&w), InflateError::InvalidBlockType);

    assert_eq!(
        raw(&[0x01, 0x03, 0x00, 0x00, 0x00, b'a', b'b', b'c']).unwrap_err(),
        InflateError::StoredLengthMismatch
    );

    for sym in [286, 287] {
        let mut w = BitWriter::default();
        w.bits(1, 1).bits(1, 2).fixed_sym(sym).bits(0, 16);
        assert_eq!(e(&w), InflateError::InvalidSymbol, "litlen {sym}");
    }
    for d in [30, 31] {
        let mut w = BitWriter::default();
        w.bits(1, 1)
            .bits(1, 2)
            .fixed_sym(97)
            .fixed_sym(257)
            .code(d, 5);
        w.bits(0, 16);
        assert_eq!(e(&w), InflateError::InvalidSymbol, "dist {d}");
    }

    // distance 2 after one byte of output
    let mut w = BitWriter::default();
    w.bits(1, 1)
        .bits(1, 2)
        .fixed_sym(97)
        .fixed_sym(257)
        .code(1, 5);
    w.fixed_sym(256);
    assert_eq!(e(&w), InflateError::DistanceTooFar);

    // HLIT 30 (287 codes), then HDIST 31 (32 codes)
    for (hlit, hdist) in [(30, 0), (29, 30), (0, 31)] {
        let mut w = BitWriter::default();
        w.bits(1, 1)
            .bits(2, 2)
            .bits(hlit, 5)
            .bits(hdist, 5)
            .bits(0, 4);
        w.bits(0, 32);
        let got = e(&w);
        let want = if hlit > 29 || hdist > 29 {
            InflateError::InvalidCodeCounts
        } else {
            InflateError::InvalidCodeLengths
        };
        assert_eq!(got, want, "hlit {hlit} hdist {hdist}");
    }

    // over-subscribed precode: three codes of length one
    let mut w = BitWriter::default();
    w.bits(1, 1).bits(2, 2).bits(0, 5).bits(0, 5).bits(0, 4);
    w.bits(1, 3).bits(1, 3).bits(1, 3).bits(0, 3).bits(0, 32);
    assert_eq!(e(&w), InflateError::InvalidCodeLengths);

    // incomplete precode: a single code of length two
    let mut w = BitWriter::default();
    w.bits(1, 1).bits(2, 2).bits(0, 5).bits(0, 5).bits(0, 4);
    w.bits(2, 3).bits(0, 3).bits(0, 3).bits(0, 3).bits(0, 32);
    assert_eq!(e(&w), InflateError::InvalidCodeLengths);

    // repeat-previous (16) as the first code length; precode: 16 and 0
    // of length one (16 -> code 1, 0 -> code 0)
    let mut w = BitWriter::default();
    w.bits(1, 1).bits(2, 2).bits(0, 5).bits(0, 5).bits(0, 4);
    w.bits(1, 3).bits(0, 3).bits(0, 3).bits(1, 3);
    w.code(1, 1).bits(0, 2).bits(0, 32);
    assert_eq!(e(&w), InflateError::InvalidCodeLengths);

    // all lengths zero: no end-of-block code
    let mut w = BitWriter::default();
    w.bits(1, 1).bits(2, 2).bits(0, 5).bits(0, 5).bits(0, 4);
    // precode: 18 and 0 of length one (0 -> code 0, 18 -> code 1)
    w.bits(0, 3).bits(0, 3).bits(1, 3).bits(1, 3);
    w.code(1, 1)
        .bits(127, 7)
        .code(1, 1)
        .bits(120 - 11, 7)
        .bits(0, 16);
    assert_eq!(e(&w), InflateError::InvalidCodeLengths);

    // repeat running past the declared number of lengths
    let mut w = BitWriter::default();
    w.bits(1, 1).bits(2, 2).bits(0, 5).bits(0, 5).bits(0, 4);
    w.bits(0, 3).bits(0, 3).bits(1, 3).bits(1, 3);
    w.code(1, 1)
        .bits(127, 7)
        .code(1, 1)
        .bits(127, 7)
        .bits(0, 16);
    assert_eq!(e(&w), InflateError::InvalidCodeLengths);

    // incomplete literal/length code with a longest code of two
    assert_eq!(
        raw(&dynamic_incomplete_litlen()).unwrap_err(),
        InflateError::InvalidCodeLengths
    );
}

fn dynamic_incomplete_litlen() -> Vec<u8> {
    // precode: 2 -> code 0 (length one), 0 -> 10, 18 -> 11 (length two)
    let mut w = BitWriter::default();
    w.bits(1, 1)
        .bits(2, 2)
        .bits(0, 5)
        .bits(0, 5)
        .bits(16 - 4, 4);
    for i in 0..16 {
        w.bits(
            match i {
                2 | 3 => 2,
                15 => 1,
                _ => 0,
            },
            3,
        );
    }
    w.code(0, 1); // lens[0] = 2
    w.code(3, 2).bits(127, 7); // 138 zeros
    w.code(3, 2).bits(117 - 11, 7); // 117 zeros
    w.code(0, 1); // lens[256] = 2
    w.code(0, 1); // distance length 2
    w.bits(0, 16);
    w.finish()
}

#[test]
fn truncated_stream_with_finish_is_an_error_and_sticks() {
    let data = fixture("text.l6.raw");
    let mut d = Decoder::new(Format::Raw, CpuFeatures::compile_time());
    let mut out = vec![0u8; 1 << 16];
    let cut = &data[..data.len() - 1];
    assert_eq!(
        d.state().inflate(cut, &mut out, Flush::Finish),
        Err(InflateError::UnexpectedEnd)
    );
    // the same error again, whatever the arguments
    assert_eq!(
        d.state().inflate(&data, &mut out, Flush::More),
        Err(InflateError::UnexpectedEnd)
    );
    let mut empty: [u8; 0] = [];
    assert_eq!(
        d.state().inflate(&[], &mut empty, Flush::Finish),
        Err(InflateError::UnexpectedEnd)
    );
    // without finish the same prefix just wants more input
    let mut d = Decoder::new(Format::Raw, CpuFeatures::compile_time());
    let p = d.state().inflate(cut, &mut out, Flush::More).unwrap();
    assert_eq!((p.consumed, p.status), (cut.len(), Status::NeedInput));
    let q = d
        .state()
        .inflate(&data[cut.len()..], &mut out[p.produced..], Flush::Finish)
        .unwrap();
    assert_eq!(q.status, Status::Done);
    assert_eq!(&out[..p.produced + q.produced], &original("text")[..]);
}

#[test]
fn reset_recovers_from_an_error() {
    let mut d = Decoder::new(Format::Raw, CpuFeatures::compile_time());
    let mut out = [0u8; 16];
    assert_eq!(
        d.state().inflate(&[0x07], &mut out, Flush::Finish),
        Err(InflateError::InvalidBlockType)
    );
    assert!(
        d.state()
            .inflate(&[0x03, 0x00], &mut out, Flush::Finish)
            .is_err()
    );
    d.state().reset(Format::Raw, CpuFeatures::portable());
    let p = d
        .state()
        .inflate(&[0x03, 0x00], &mut out, Flush::Finish)
        .unwrap();
    assert_eq!((p.produced, p.status), (0, Status::Done));
    assert!(d.state().is_done());
}

#[test]
fn zeroed_state_is_valid_but_not_reset() {
    let mut mem = vec![0u64; Inflate::SIZE / 8].into_boxed_slice();
    let bytes =
        unsafe { core::slice::from_raw_parts_mut(mem.as_mut_ptr().cast::<u8>(), Inflate::SIZE) };
    // SAFETY: zeroed, aligned, exactly SIZE long.
    let d = unsafe { Inflate::from_zeroed(bytes) };
    assert_eq!(
        format!("{d:?}"),
        "Inflate { format: \"raw\", stage: \"unset\", .. }"
    );
    let mut out = [0u8; 4];
    assert_eq!(
        d.inflate(&[0x03, 0x00], &mut out, Flush::Finish),
        Err(InflateError::NotReset)
    );
    d.reset(Format::Raw, CpuFeatures::compile_time());
    assert!(d.inflate(&[0x03, 0x00], &mut out, Flush::Finish).is_ok());
}

#[test]
fn from_bytes_mut_checks_length_and_alignment() {
    let mut mem = vec![0u64; Inflate::SIZE / 8 + 1].into_boxed_slice();
    let len = mem.len() * 8;
    let bytes = unsafe { core::slice::from_raw_parts_mut(mem.as_mut_ptr().cast::<u8>(), len) };
    unsafe {
        assert_eq!(
            Inflate::from_bytes_mut(&mut bytes[..Inflate::SIZE - 1]).err(),
            Some(LayoutError)
        );
        assert_eq!(
            Inflate::from_bytes_mut(&mut bytes[1..]).err(),
            Some(LayoutError)
        );
        assert!(Inflate::from_bytes_mut(&mut bytes[8..]).is_ok());
        assert!(Inflate::from_bytes_mut(&mut bytes[..Inflate::SIZE]).is_ok());
    }
    assert_eq!(Inflate::SIZE, core::mem::size_of::<Inflate>());
}

#[test]
fn two_states_built_the_same_way_stay_byte_identical() {
    let data = fixture("mixed.flush.raw");
    let cpu = CpuFeatures::compile_time();
    let mut a = Decoder::new(Format::Raw, cpu);
    let mut b = Decoder::new(Format::Raw, cpu);
    let (mut oa, mut ob) = (vec![0u8; 1000], vec![0u8; 1000]);
    let mut pos = 0;
    loop {
        let end = (pos + 333).min(data.len());
        let pa = a
            .state()
            .inflate(&data[pos..end], &mut oa, flush_if(end == data.len()));
        let pb = b
            .state()
            .inflate(&data[pos..end], &mut ob, flush_if(end == data.len()));
        assert_eq!(pa, pb);
        assert_eq!(oa, ob);
        assert!(a.bytes() == b.bytes());
        let p = pa.unwrap();
        pos += p.consumed;
        if p.status == Status::Done {
            break;
        }
    }
}

#[test]
fn error_display_is_lowercase_without_period() {
    for e in [
        InflateError::NotReset,
        InflateError::InvalidBlockType,
        InflateError::StoredLengthMismatch,
        InflateError::InvalidCodeCounts,
        InflateError::InvalidCodeLengths,
        InflateError::InvalidSymbol,
        InflateError::DistanceTooFar,
        InflateError::UnexpectedEnd,
    ] {
        let s = e.to_string();
        assert!(
            s.chars().next().unwrap().is_lowercase() && !s.ends_with('.'),
            "{s}"
        );
        let _: &dyn core::error::Error = &e;
    }
    assert!(!LayoutError.to_string().ends_with('.'));
}

#[test]
fn public_types_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<Inflate>();
    check::<InflateError>();
    check::<LayoutError>();
    check::<torajs_flate::Progress>();
    check::<torajs_flate::crc32::Crc32>();
    check::<torajs_flate::adler32::Adler32>();
    check::<CpuFeatures>();
    check::<Format>();
}
