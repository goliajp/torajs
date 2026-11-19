//! The encoder: round trips through the decoder at every level and
//! format, chunking that does not change the output, the stream framing,
//! sticky errors, and the state's memory contract.

#![allow(unsafe_code)]

mod common;

use common::{Encoder, deflate_all, deflate_chunked, inflate_all, inflate_chunked, lcg, text};
use torajs_flate::cpu::CpuFeatures;
use torajs_flate::deflate::{Deflate, DeflateError, Level};
use torajs_flate::{Flush, Format, LayoutError, Status};

const FORMATS: [Format; 3] = [Format::Raw, Format::Zlib, Format::Gzip];

fn levels() -> impl Iterator<Item = Level> {
    (0..=9).map(|l| Level::new(l).unwrap())
}

/// Inputs that exercise literals, short and long matches, long runs,
/// incompressible data and matches across window slides.
fn corpus() -> Vec<(&'static str, Vec<u8>)> {
    let t = text(40_000, 11);
    vec![
        ("empty", Vec::new()),
        ("one", b"x".to_vec()),
        ("two", b"xy".to_vec()),
        ("text", text(100_000, 12)),
        ("random", lcg(70_000, 13)),
        ("zeros", vec![0; 200_000]),
        // repeats of a 40 KB block: distances just over and under 32 KiB
        (
            "far",
            [&t[..], &t[..32_000], &t[..], &lcg(5_000, 14)[..], &t[..]].concat(),
        ),
        (
            "mixed",
            [
                text(30_000, 15),
                lcg(20_000, 16),
                vec![7; 70_000],
                text(90_000, 15),
            ]
            .concat(),
        ),
    ]
}

fn decode(format: Format, data: &[u8]) -> Vec<u8> {
    inflate_all(format, data).expect("the decoder accepts the encoder's output")
}

#[test]
fn every_level_and_format_round_trips() {
    for (name, data) in corpus() {
        for format in FORMATS {
            for level in levels() {
                let z = deflate_all(format, level, &data);
                assert_eq!(decode(format, &z), data, "{name} {format:?} {level:?}");
            }
        }
    }
}

#[test]
fn chunking_does_not_change_the_output() {
    for (name, data) in corpus() {
        let data = &data[..data.len().min(60_000)];
        for level in [Level::NONE, Level::FASTEST, Level::DEFAULT, Level::BEST] {
            let whole = deflate_all(Format::Gzip, level, data);
            for (inc, outc) in [(1, 4096), (7, 7), (4096, 1), (65_537, 300)] {
                if inc == 1 && data.len() > 20_000 {
                    continue;
                }
                let z = deflate_chunked(Format::Gzip, level, data, inc, outc);
                assert_eq!(z, whole, "{name} {level:?} in {inc} out {outc}");
            }
        }
    }
}

#[test]
fn chunking_across_window_slides_does_not_change_the_output() {
    let data = [
        text(150_000, 31),
        lcg(10_000, 32),
        vec![9; 40_000],
        text(100_000, 31),
    ]
    .concat();
    for l in 4..=6 {
        let level = Level::new(l).unwrap();
        let whole = deflate_all(Format::Gzip, level, &data);
        assert_eq!(decode(Format::Gzip, &whole), data, "{level:?}");
        for (inc, outc) in [(1000, 4096), (65_537, 300), (263, 263)] {
            let z = deflate_chunked(Format::Gzip, level, &data, inc, outc);
            assert_eq!(z, whole, "{level:?} in {inc} out {outc}");
        }
    }
}

#[test]
fn large_input_round_trips_at_the_default_level() {
    let data = [text(1 << 20, 21), lcg(1 << 18, 22), text(1 << 19, 23)].concat();
    for format in FORMATS {
        let z = deflate_chunked(format, Level::DEFAULT, &data, 100_000, 50_000);
        assert!(z.len() < data.len() / 2, "{format:?} {}", z.len());
        let (out, rest) =
            inflate_chunked(format, CpuFeatures::portable(), &z, 65_536, 65_536).unwrap();
        assert_eq!(rest, 0);
        assert_eq!(out, data, "{format:?}");
    }
}

#[test]
fn empty_streams_have_the_minimal_size() {
    assert_eq!(deflate_all(Format::Raw, Level::DEFAULT, b""), [0x03, 0x00]);
    assert_eq!(deflate_all(Format::Zlib, Level::DEFAULT, b"").len(), 8);
    assert_eq!(deflate_all(Format::Gzip, Level::DEFAULT, b"").len(), 20);
    assert_eq!(
        deflate_all(Format::Raw, Level::NONE, b""),
        [0x01, 0x00, 0x00, 0xff, 0xff]
    );
}

#[test]
fn headers_follow_zlib_and_gzip() {
    for (level, flg) in [
        (0, 0x01),
        (1, 0x01),
        (2, 0x5e),
        (5, 0x5e),
        (6, 0x9c),
        (9, 0xda),
    ] {
        let z = deflate_all(Format::Zlib, Level::new(level).unwrap(), b"abc");
        assert_eq!(z[..2], [0x78, flg], "level {level}");
    }
    let g = deflate_all(Format::Gzip, Level::DEFAULT, b"abc");
    assert_eq!(g[..10], [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255]);
    let n = g.len();
    assert_eq!(g[n - 4..], 3u32.to_le_bytes());
    assert_eq!(deflate_all(Format::Gzip, Level::BEST, b"abc")[8], 2);
    assert_eq!(deflate_all(Format::Gzip, Level::FASTEST, b"abc")[8], 4);
}

#[test]
fn the_header_comes_out_before_any_input() {
    let mut e = Encoder::new(Format::Gzip, Level::DEFAULT, CpuFeatures::compile_time());
    let mut out = [0u8; 64];
    let p = e.state().deflate(b"", &mut out, Flush::More).unwrap();
    assert_eq!((p.produced, p.status), (10, Status::NeedInput));
    let p = e.state().deflate(&[0; 100], &mut out, Flush::More).unwrap();
    assert_eq!(
        (p.consumed, p.produced, p.status),
        (100, 0, Status::NeedInput)
    );
}

#[test]
fn level_zero_writes_stored_blocks() {
    let data = lcg(100_000, 31);
    let z = deflate_all(Format::Raw, Level::NONE, &data);
    // one 5-byte block header per block of at most 32 KiB
    assert!(z.len() > data.len() && z.len() < data.len() + 5 * 5);
    assert_eq!(z[0] & 0b111, 0b000);
    assert_eq!(decode(Format::Raw, &z), data);
}

#[test]
fn incompressible_blocks_fall_back_to_stored() {
    let data = lcg(50_000, 32);
    let z = deflate_all(Format::Raw, Level::DEFAULT, &data);
    assert!(z.len() <= data.len() + 32, "{}", z.len());
}

#[test]
fn higher_levels_are_not_larger_on_text() {
    let data = text(200_000, 41);
    let l1 = deflate_all(Format::Raw, Level::FASTEST, &data).len();
    let l6 = deflate_all(Format::Raw, Level::DEFAULT, &data).len();
    let l9 = deflate_all(Format::Raw, Level::BEST, &data).len();
    assert!(l9 <= l6 && l6 <= l1, "{l1} {l6} {l9}");
    assert!(l6 * 3 < data.len(), "{l6}");
}

#[test]
fn not_reset_is_an_error_and_sticks() {
    let mut mem = vec![0u64; Deflate::SIZE.div_ceil(8)].into_boxed_slice();
    // SAFETY: a u64 slice viewed as bytes of the same length.
    let bytes =
        unsafe { core::slice::from_raw_parts_mut(mem.as_mut_ptr().cast::<u8>(), mem.len() * 8) };
    // SAFETY: zeroed, aligned to 8, SIZE long.
    let e = unsafe { Deflate::from_zeroed(bytes) };
    assert_eq!(
        format!("{e:?}"),
        r#"Deflate { format: "raw", level: 0, stage: "unset", .. }"#
    );
    let mut out = [0u8; 16];
    for _ in 0..3 {
        assert_eq!(
            e.deflate(b"abc", &mut out, Flush::Finish),
            Err(DeflateError::NotReset)
        );
    }
    e.reset(Format::Raw, Level::DEFAULT, CpuFeatures::portable());
    let p = e.deflate(b"abc", &mut out, Flush::Finish).unwrap();
    assert_eq!(p.status, Status::Done);
    assert!(e.is_done());
}

#[test]
fn input_after_finish_is_an_error_and_sticks() {
    let mut e = Encoder::new(Format::Zlib, Level::DEFAULT, CpuFeatures::compile_time());
    let mut out = [0u8; 64];
    let p = e.state().deflate(b"abc", &mut out, Flush::Finish).unwrap();
    assert_eq!(p.status, Status::Done);
    // more calls without input keep answering Done
    let p = e.state().deflate(b"", &mut out, Flush::More).unwrap();
    assert_eq!((p.produced, p.status), (0, Status::Done));
    for input in [&b"d"[..], b"", b"efg"] {
        assert_eq!(
            e.state().deflate(input, &mut out, Flush::Finish),
            Err(DeflateError::InputAfterFinish)
        );
    }
    e.state()
        .reset(Format::Zlib, Level::DEFAULT, CpuFeatures::compile_time());
    assert!(e.state().deflate(b"d", &mut out, Flush::Finish).is_ok());
}

#[test]
fn finish_with_a_full_output_keeps_going_without_input() {
    let data = text(30_000, 51);
    let mut e = Encoder::new(Format::Gzip, Level::DEFAULT, CpuFeatures::compile_time());
    let mut out = Vec::new();
    let mut buf = [0u8; 100];
    let p = e.state().deflate(&data, &mut buf, Flush::Finish).unwrap();
    assert_eq!(p.status, Status::NeedOutput);
    let mut pos = p.consumed;
    out.extend_from_slice(&buf[..p.produced]);
    loop {
        let p = e
            .state()
            .deflate(&data[pos..], &mut buf, Flush::Finish)
            .unwrap();
        pos += p.consumed;
        out.extend_from_slice(&buf[..p.produced]);
        if p.status == Status::Done {
            break;
        }
    }
    assert_eq!(decode(Format::Gzip, &out), data);
}

#[test]
fn from_bytes_mut_checks_layout_and_resumes_the_same_stream() {
    let mut short = vec![0u64; Deflate::SIZE / 8 - 1];
    // SAFETY: a u64 slice viewed as bytes of the same length.
    let b = unsafe {
        core::slice::from_raw_parts_mut(short.as_mut_ptr().cast::<u8>(), short.len() * 8)
    };
    // SAFETY: the bytes are never handed out as a state.
    assert_eq!(
        unsafe { Deflate::from_bytes_mut(b) }.err(),
        Some(LayoutError)
    );
    let mut long = vec![0u64; Deflate::SIZE / 8 + 1];
    // SAFETY: as above.
    let b =
        unsafe { core::slice::from_raw_parts_mut(long.as_mut_ptr().cast::<u8>(), long.len() * 8) };
    // SAFETY: as above.
    assert_eq!(
        unsafe { Deflate::from_bytes_mut(&mut b[1..]) }.err(),
        Some(LayoutError)
    );

    // two instances built the same way answer every call the same way
    let data = text(50_000, 61);
    let cpu = CpuFeatures::compile_time();
    let mut a = Encoder::new(Format::Gzip, Level::DEFAULT, cpu);
    let mut b = Encoder::new(Format::Gzip, Level::DEFAULT, cpu);
    let (mut oa, mut ob) = (vec![0u8; 777], vec![0u8; 777]);
    let mut pos = 0;
    loop {
        let end = (pos + 3333).min(data.len());
        let fl = common::flush_if(end == data.len());
        let pa = a.state().deflate(&data[pos..end], &mut oa, fl).unwrap();
        let pb = b.state().deflate(&data[pos..end], &mut ob, fl).unwrap();
        assert_eq!(pa, pb);
        assert_eq!(oa, ob);
        pos += pa.consumed;
        if pa.status == Status::Done {
            break;
        }
    }
}

#[test]
fn level_values() {
    assert_eq!(Level::new(10), None);
    assert_eq!(Level::new(6), Some(Level::DEFAULT));
    assert_eq!(Level::default(), Level::DEFAULT);
    assert_eq!(Level::BEST.get(), 9);
    assert!(Level::NONE < Level::FASTEST);
    let e = Encoder::new(Format::Raw, Level::BEST, CpuFeatures::portable())
        .state()
        .level();
    assert_eq!(e, Level::BEST);
}

#[test]
fn errors_display_lowercase_without_period() {
    for e in [DeflateError::NotReset, DeflateError::InputAfterFinish] {
        let s = e.to_string();
        assert!(
            !s.ends_with('.') && s.chars().next().unwrap().is_lowercase(),
            "{s}"
        );
    }
}

#[test]
fn public_types_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<Deflate>();
    check::<DeflateError>();
    check::<Level>();
}

/// Random inputs, chunk sizes, output sizes and flush sequences: every
/// call must either succeed or return one of the documented errors, and
/// the finished output must decode to the input.
#[test]
fn random_calls_never_panic() {
    let mut x = 0x1234_5678_9abc_def0u64;
    let mut next = |m: usize| {
        x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (x >> 33) as usize % m.max(1)
    };
    for round in 0..300 {
        let n = next(90_000);
        let data = match round % 3 {
            0 => text(n, round as u64),
            1 => lcg(n, round as u64),
            _ => [text(n / 2, 1), vec![round as u8; n / 2]].concat(),
        };
        let format = FORMATS[next(3)];
        let level = Level::new(next(10) as u8).unwrap();
        let mut e = Encoder::new(format, level, CpuFeatures::compile_time());
        let mut out = Vec::new();
        let mut buf = vec![0u8; 1 + next(70_000)];
        let mut pos = 0;
        loop {
            let take = next(40_000);
            let end = (pos + take).min(data.len());
            let fl = if end == data.len() && next(4) != 0 {
                Flush::Finish
            } else {
                Flush::More
            };
            let p = e.state().deflate(&data[pos..end], &mut buf, fl).unwrap();
            out.extend_from_slice(&buf[..p.produced]);
            pos += p.consumed;
            if p.status == Status::Done {
                break;
            }
        }
        assert_eq!(decode(format, &out), data, "round {round}");
    }
}
