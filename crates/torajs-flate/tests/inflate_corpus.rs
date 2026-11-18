//! Streams produced by the system zlib (see `tests/data`), decoded whole
//! and split at many input and output sizes, plus truncated and
//! bit-flipped copies that must never make the decoder panic.

mod common;

use common::{fixture, inflate_chunked, lcg, original, text};
use torajs_flate::Format;
use torajs_flate::adler32::adler32;
use torajs_flate::cpu::CpuFeatures;
use torajs_flate::crc32::crc32;

const RAW: [&str; 15] = [
    "text.l6.raw",
    "text.l1.raw",
    "text.l9.raw",
    "text.huffman.raw",
    "text.rle.raw",
    "text.fixed.raw",
    "random.l6.raw",
    "random.l0.raw",
    "zeros.l6.raw",
    "one.l6.raw",
    "empty.l6.raw",
    "long.l9.raw",
    "mixed.l6.raw",
    "mixed.flush.raw",
    "textraw.l6.raw",
];

const CPUS: [CpuFeatures; 2] = [CpuFeatures::portable(), CpuFeatures::compile_time()];

#[test]
fn generators_match_the_fixture_script() {
    // CRC-32 and Adler-32 of the originals, as Python's zlib computes them
    let cases: [(&str, u32, u32); 7] = [
        ("text", 0xdc92_94b7, 0x2772_dcf7),
        ("random", 0xd704_027e, 0xcadd_a9e5),
        ("zeros", 0x16b7_b325, 0xc350_0001),
        ("one", 0xd3d9_9e8b, 0x0042_0042),
        ("empty", 0, 1),
        ("long", 0xe74d_3c93, 0x944d_1dbd),
        ("mixed", 0xf776_762d, 0x2fed_ec72),
    ];
    for (name, crc, adler) in cases {
        let o = original(name);
        for cpu in CPUS {
            assert_eq!(crc32(cpu, &o), crc, "{name}");
        }
        assert_eq!(adler32(&o), adler, "{name}");
    }
    assert_eq!(&text(10, 1), &text(20000, 1)[..10]);
    assert_eq!(lcg(3, 2).len(), 3);
}

#[test]
fn whole_streams() {
    for name in RAW {
        for cpu in CPUS {
            let data = fixture(name);
            let (out, rest) = inflate_chunked(Format::Raw, cpu, &data, data.len(), 1 << 20)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(rest, 0, "{name}");
            assert!(out == original(name), "{name}");
        }
    }
}

#[test]
fn split_input_and_output() {
    for name in RAW {
        let data = fixture(name);
        let want = original(name);
        for (inc, outc) in [
            (1, 1 << 16),
            (7, 7),
            (4096, 1),
            (4096, 4096),
            (1, 300),
            (13, 65_536),
        ] {
            let (out, _) =
                inflate_chunked(Format::Raw, CpuFeatures::compile_time(), &data, inc, outc)
                    .unwrap_or_else(|e| panic!("{name} {inc}/{outc}: {e}"));
            assert!(out == want, "{name} {inc}/{outc}");
        }
    }
}

#[test]
fn every_truncation_is_an_error_or_the_whole_output() {
    for name in [
        "text.l6.raw",
        "text.fixed.raw",
        "mixed.flush.raw",
        "random.l0.raw",
        "one.l6.raw",
    ] {
        let data = fixture(name);
        let want = original(name);
        for cut in 0..data.len() {
            for inc in [cut.max(1), 5] {
                let r = inflate_chunked(
                    Format::Raw,
                    CpuFeatures::compile_time(),
                    &data[..cut],
                    inc,
                    977,
                );
                if let Ok((out, _)) = r {
                    assert!(out == want, "{name} cut {cut}");
                }
            }
        }
    }
}

/// Flips random bits. A raw stream has no checksum, so a flip may decode
/// to different bytes; the property is that every input terminates with
/// a result instead of a panic, and the output stays bounded.
#[test]
fn random_bit_flips_never_panic() {
    let mut x = 0x1234_5678_9abc_def0u64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for name in [
        "text.l6.raw",
        "text.fixed.raw",
        "long.l9.raw",
        "random.l0.raw",
        "mixed.flush.raw",
    ] {
        let data = fixture(name);
        let want = original(name);
        let (mut ok, mut err) = (0, 0);
        for _ in 0..2000 {
            let mut d = data.clone();
            for _ in 0..1 + next() % 3 {
                let bit = (next() % (d.len() as u64 * 8)) as usize;
                d[bit / 8] ^= 1 << (bit % 8);
            }
            let inc = 1 + (next() % 5000) as usize;
            match inflate_chunked(Format::Raw, CpuFeatures::compile_time(), &d, inc, 4093) {
                Ok((out, _)) => {
                    assert!(out.len() <= want.len() + (1 << 22));
                    ok += 1;
                }
                Err(_) => err += 1,
            }
        }
        assert!(ok + err == 2000 && err > 0, "{name}: {ok} ok, {err} errors");
    }
}

#[test]
fn random_garbage_never_panics() {
    for seed in 0..3000u64 {
        let d = lcg(1 + (seed as usize * 37) % 700, seed);
        let _ = inflate_chunked(
            Format::Raw,
            CpuFeatures::compile_time(),
            &d,
            1 + seed as usize % 64,
            300,
        );
    }
}
