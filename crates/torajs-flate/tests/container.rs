//! zlib (RFC 1950) and gzip (RFC 1952) framing: streams from the system
//! zlib and gzip, every header and trailer error, data after the end of
//! the stream, and corrupted copies that must decode correctly or fail.

mod common;

use common::{Decoder, fixture, inflate_all, inflate_chunked, original};
use torajs_flate::Status;
use torajs_flate::cpu::CpuFeatures;
use torajs_flate::inflate::InflateError;
use torajs_flate::{Flush, Format};

const CPUS: [CpuFeatures; 2] = [CpuFeatures::portable(), CpuFeatures::compile_time()];

/// `printf 'hello\n' | gzip -n`
const HELLO_GZ: [u8; 26] = [
    0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0xe7,
    0x02, 0x00, 0x20, 0x30, 0x3a, 0x36, 0x06, 0x00, 0x00, 0x00,
];

/// "hello\n" in the zlib format, level 6
const HELLO_ZLIB: [u8; 14] = [
    0x78, 0x9c, 0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0xe7, 0x02, 0x00, 0x08, 0x4b, 0x02, 0x1f,
];

fn fixtures() -> Vec<(&'static str, Format, Vec<u8>)> {
    let mixed = original("mixed");
    vec![
        ("text.l6.zlib", Format::Zlib, original("text")),
        ("one.l9.zlib", Format::Zlib, original("one")),
        ("empty.l6.zlib", Format::Zlib, Vec::new()),
        ("mixed.w9.zlib", Format::Zlib, mixed[..400].to_vec()),
        ("text.l6.gz", Format::Gzip, original("text")),
        ("empty.gz", Format::Gzip, Vec::new()),
        ("text.allflags.gz", Format::Gzip, original("text")),
        ("mixed.name.gz", Format::Gzip, mixed),
    ]
}

#[test]
fn known_vectors() {
    assert_eq!(inflate_all(Format::Gzip, &HELLO_GZ).unwrap(), b"hello\n");
    assert_eq!(inflate_all(Format::Zlib, &HELLO_ZLIB).unwrap(), b"hello\n");
}

#[test]
fn system_streams_whole_and_split() {
    for (name, format, want) in fixtures() {
        let data = fixture(name);
        for cpu in CPUS {
            for (inc, outc) in [
                (data.len(), 1 << 20),
                (1, 1 << 16),
                (7, 7),
                (4096, 1),
                (3, 300),
            ] {
                let (out, rest) = inflate_chunked(format, cpu, &data, inc, outc)
                    .unwrap_or_else(|e| panic!("{name} {inc}/{outc}: {e}"));
                assert_eq!(rest, 0, "{name}");
                assert!(out == want, "{name} {inc}/{outc}");
            }
        }
    }
}

fn err(format: Format, data: &[u8]) -> InflateError {
    inflate_all(format, data).unwrap_err()
}

#[test]
fn zlib_header_errors() {
    let body = &HELLO_ZLIB[2..];
    // CMF with method 7 and 15, each with a valid FCHECK
    for cmf in [0x77u8, 0x7f] {
        let flg = (31 - (u32::from(cmf) * 256 % 31)) as u8 % 31;
        let data = [&[cmf, flg][..], body].concat();
        assert_eq!(
            err(Format::Zlib, &data),
            InflateError::InvalidHeader,
            "{cmf:#x}"
        );
    }
    // window size 64 KiB (CINFO 8)
    let flg = (31 - (0x88u32 * 256 % 31)) as u8 % 31;
    assert_eq!(
        err(Format::Zlib, &[&[0x88, flg][..], body].concat()),
        InflateError::InvalidHeader
    );
    // FCHECK off by one
    assert_eq!(
        err(Format::Zlib, &[&[0x78, 0x9d][..], body].concat()),
        InflateError::InvalidHeader
    );
    // FDICT set: 0x78 0xbb passes FCHECK
    assert_eq!((0x78u32 * 256 + 0xbb) % 31, 0);
    assert_eq!(
        err(Format::Zlib, &[&[0x78, 0xbb][..], body].concat()),
        InflateError::PresetDictionary
    );
    // a gzip stream read as zlib
    assert_eq!(err(Format::Zlib, &HELLO_GZ), InflateError::InvalidHeader);
}

#[test]
fn gzip_header_errors() {
    for (i, v) in [(0usize, 0x1e), (1, 0x8c), (2, 7), (3, 0x20), (3, 0x80)] {
        let mut d = HELLO_GZ;
        d[i] = v;
        assert_eq!(
            err(Format::Gzip, &d),
            InflateError::InvalidHeader,
            "byte {i}"
        );
    }
    // zlib data read as gzip
    assert_eq!(err(Format::Gzip, &HELLO_ZLIB), InflateError::InvalidHeader);
    // a changed file name breaks the header CRC-16
    let mut d = fixture("text.allflags.gz");
    let at = d.windows(8).position(|w| w == b"text.txt").unwrap();
    d[at] = b'T';
    assert_eq!(err(Format::Gzip, &d), InflateError::HeaderChecksumMismatch);
}

#[test]
fn trailer_errors() {
    let mut d = HELLO_GZ;
    d[18] ^= 1;
    assert_eq!(err(Format::Gzip, &d), InflateError::ChecksumMismatch);
    let mut d = HELLO_GZ;
    d[22] = 7;
    assert_eq!(err(Format::Gzip, &d), InflateError::LengthMismatch);
    let mut d = HELLO_ZLIB;
    d[13] ^= 0x80;
    assert_eq!(err(Format::Zlib, &d), InflateError::ChecksumMismatch);
    // a changed literal is caught by the checksum
    let mut d = HELLO_ZLIB;
    d[3] ^= 0x04;
    assert!(inflate_all(Format::Zlib, &d).is_err());
}

#[test]
fn data_after_the_end_is_an_error() {
    let raw = [0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c'];
    for (format, data) in [
        (Format::Raw, &raw[..]),
        (Format::Zlib, &HELLO_ZLIB[..]),
        (Format::Gzip, &HELLO_GZ[..]),
    ] {
        let extra = [data, &[0][..]].concat();
        assert_eq!(
            err(format, &extra),
            InflateError::TrailingData,
            "{format:?}"
        );
        // the extra byte in a later call
        let mut dec = Decoder::new(format, CpuFeatures::compile_time());
        let mut out = [0u8; 64];
        let p = dec.state().inflate(data, &mut out, Flush::More).unwrap();
        assert_eq!((p.consumed, p.status), (data.len(), Status::Done));
        let p = dec.state().inflate(&[], &mut out, Flush::Finish).unwrap();
        assert_eq!(p.status, Status::Done);
        assert_eq!(
            dec.state().inflate(&[0x1f], &mut out, Flush::Finish),
            Err(InflateError::TrailingData)
        );
    }
    // two gzip members back to back: the second one is data after the end
    let two = [&HELLO_GZ[..], &HELLO_GZ[..]].concat();
    assert_eq!(err(Format::Gzip, &two), InflateError::TrailingData);
}

#[test]
fn empty_and_truncated_input() {
    for format in [Format::Raw, Format::Zlib, Format::Gzip] {
        assert_eq!(err(format, &[]), InflateError::UnexpectedEnd, "{format:?}");
    }
    for cut in 0..HELLO_GZ.len() {
        assert_eq!(
            err(Format::Gzip, &HELLO_GZ[..cut]),
            InflateError::UnexpectedEnd,
            "{cut}"
        );
    }
    for cut in 0..HELLO_ZLIB.len() {
        assert_eq!(
            err(Format::Zlib, &HELLO_ZLIB[..cut]),
            InflateError::UnexpectedEnd,
            "{cut}"
        );
    }
}

#[test]
fn every_truncation_is_an_error() {
    for (name, format, _) in fixtures() {
        let data = fixture(name);
        for cut in 0..data.len() {
            for inc in [cut.max(1), 5] {
                let r =
                    inflate_chunked(format, CpuFeatures::compile_time(), &data[..cut], inc, 977);
                assert!(r.is_err(), "{name} cut {cut}");
            }
        }
    }
}

/// With a checksum in the trailer, a corrupted stream either fails or
/// still decodes to the original (a flip in a field nothing checks,
/// such as MTIME or OS).
#[test]
fn random_bit_flips_fail_or_decode_correctly() {
    let mut x = 0x0bad_5eed_1234_5678u64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for (name, format, want) in fixtures() {
        let data = fixture(name);
        let (mut ok, mut bad) = (0, 0);
        for _ in 0..1500 {
            let mut d = data.clone();
            for _ in 0..1 + next() % 3 {
                let bit = (next() % (d.len() as u64 * 8)) as usize;
                d[bit / 8] ^= 1 << (bit % 8);
            }
            let inc = 1 + (next() % 3000) as usize;
            match inflate_chunked(format, CpuFeatures::compile_time(), &d, inc, 4093) {
                Ok((out, _)) => {
                    assert!(
                        out == want,
                        "{name}: corrupted stream decoded to other bytes"
                    );
                    ok += 1;
                }
                Err(_) => bad += 1,
            }
        }
        assert!(bad > 0, "{name}: {ok} ok");
    }
}
