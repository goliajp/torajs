//! Shared helpers: a decoder and an encoder in zeroed memory, chunked
//! drivers, the generators of the fixture originals, and a bit writer
//! for hand-built streams.

#![allow(dead_code, unsafe_code)]

use torajs_flate::Status;
use torajs_flate::cpu::CpuFeatures;
use torajs_flate::deflate::{Deflate, Level};
use torajs_flate::inflate::{Inflate, InflateError};
use torajs_flate::{Flush, Format};

/// `Flush::Finish` for the last chunk of a stream, `Flush::More` before it.
pub fn flush_if(last: bool) -> Flush {
    if last { Flush::Finish } else { Flush::More }
}

/// A decoder state in its own zeroed, 8-byte aligned allocation.
pub struct Decoder {
    mem: Box<[u64]>,
}

impl Decoder {
    pub fn new(format: Format, cpu: CpuFeatures) -> Self {
        let mut d = Decoder {
            mem: vec![0u64; Inflate::SIZE.div_ceil(8)].into_boxed_slice(),
        };
        // SAFETY: the allocation is zeroed, aligned to 8 and SIZE long.
        unsafe { Inflate::from_zeroed(d.bytes()) }.reset(format, cpu);
        d
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        let len = self.mem.len() * 8;
        // SAFETY: a u64 slice viewed as bytes of the same length.
        unsafe { core::slice::from_raw_parts_mut(self.mem.as_mut_ptr().cast::<u8>(), len) }
    }

    pub fn state(&mut self) -> &mut Inflate {
        // SAFETY: the bytes were only written through the state handed out
        // by `from_zeroed` or an earlier `from_bytes_mut`.
        unsafe { Inflate::from_bytes_mut(self.bytes()) }.expect("aligned and long enough")
    }
}

/// Decodes `data` feeding `in_chunk` bytes and offering `out_chunk` bytes
/// of output per call. Returns the output and the input left over after
/// the end of the stream.
pub fn inflate_chunked(
    format: Format,
    cpu: CpuFeatures,
    data: &[u8],
    in_chunk: usize,
    out_chunk: usize,
) -> Result<(Vec<u8>, usize), InflateError> {
    let mut d = Decoder::new(format, cpu);
    let mut out = Vec::new();
    let mut buf = vec![0u8; out_chunk];
    let mut pos = 0;
    let mut calls = 0usize;
    loop {
        let end = (pos + in_chunk).min(data.len());
        let finish = end == data.len();
        let p = d
            .state()
            .inflate(&data[pos..end], &mut buf, flush_if(finish))?;
        out.extend_from_slice(&buf[..p.produced]);
        pos += p.consumed;
        calls += 1;
        assert!(calls < 50_000_000, "no progress");
        match p.status {
            Status::Done => return Ok((out, data.len() - pos)),
            Status::NeedInput => assert_eq!(pos, end, "NeedInput with input left"),
            Status::NeedOutput => assert_eq!(p.produced, out_chunk),
        }
    }
}

/// Decodes a whole stream in one call per output buffer of 64 KiB.
pub fn inflate_all(format: Format, data: &[u8]) -> Result<Vec<u8>, InflateError> {
    inflate_chunked(
        format,
        CpuFeatures::compile_time(),
        data,
        data.len(),
        1 << 16,
    )
    .map(|(o, _)| o)
}

pub fn fixture(name: &str) -> Vec<u8> {
    let p = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&p).unwrap_or_else(|e| panic!("{p}: {e}"))
}

fn step(x: &mut u64) -> u8 {
    *x = x
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*x >> 56) as u8
}

pub fn lcg(n: usize, seed: u64) -> Vec<u8> {
    let mut x = seed;
    (0..n).map(|_| step(&mut x)).collect()
}

const WORDS: [&[u8]; 16] = [
    b"the", b"quick", b"brown", b"fox", b"jumps", b"over", b"lazy", b"dog", b"deflate", b"stream",
    b"window", b"huffman", b"code", b"block", b"match", b"literal",
];

pub fn text(n: usize, seed: u64) -> Vec<u8> {
    let mut x = seed;
    let mut out = Vec::new();
    while out.len() < n {
        let r = step(&mut x);
        out.extend_from_slice(WORDS[usize::from(r % 16)]);
        out.push(if r.is_multiple_of(11) { b'\n' } else { b' ' });
    }
    out.truncate(n);
    out
}

/// The original of a fixture, by the part of its name before the first
/// dot.
pub fn original(name: &str) -> Vec<u8> {
    let stem = name.split('.').next().unwrap_or(name);
    match stem {
        "text" => text(20000, 1),
        "random" => lcg(6000, 2),
        "zeros" => vec![0; 50000],
        "one" => b"A".to_vec(),
        "empty" => Vec::new(),
        "long" => [lcg(2000, 3), text(30000, 4), lcg(2000, 3)].concat(),
        "mixed" => [text(8000, 5), lcg(3000, 6), text(8000, 7)].concat(),
        "textraw" => fixture("text.l6.raw"),
        _ => panic!("no original for {name}"),
    }
}

/// Writes bits least significant first, as DEFLATE packs them.
#[derive(Default)]
pub struct BitWriter {
    pub bytes: Vec<u8>,
    nbits: usize,
}

impl BitWriter {
    pub fn bits(&mut self, value: u32, n: u32) -> &mut Self {
        for i in 0..n {
            if self.nbits.is_multiple_of(8) {
                self.bytes.push(0);
            }
            if (value >> i) & 1 != 0 {
                *self.bytes.last_mut().unwrap() |= 1 << (self.nbits % 8);
            }
            self.nbits += 1;
        }
        self
    }

    /// A Huffman code, most significant bit first.
    pub fn code(&mut self, code: u32, n: u32) -> &mut Self {
        for i in (0..n).rev() {
            self.bits((code >> i) & 1, 1);
        }
        self
    }

    /// A literal/length symbol of the fixed code.
    pub fn fixed_sym(&mut self, sym: u32) -> &mut Self {
        match sym {
            0..=143 => self.code(0x30 + sym, 8),
            144..=255 => self.code(0x190 + sym - 144, 9),
            256..=279 => self.code(sym - 256, 7),
            _ => self.code(0xc0 + sym - 280, 8),
        }
    }

    pub fn finish(&self) -> Vec<u8> {
        self.bytes.clone()
    }
}

/// An encoder state in its own zeroed, 8-byte aligned allocation.
pub struct Encoder {
    mem: Box<[u64]>,
}

impl Encoder {
    pub fn new(format: Format, level: Level, cpu: CpuFeatures) -> Self {
        let mut e = Encoder {
            mem: vec![0u64; Deflate::SIZE.div_ceil(8)].into_boxed_slice(),
        };
        // SAFETY: the allocation is zeroed, aligned to 8 and SIZE long.
        unsafe { Deflate::from_zeroed(e.bytes()) }.reset(format, level, cpu);
        e
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        let len = self.mem.len() * 8;
        // SAFETY: a u64 slice viewed as bytes of the same length.
        unsafe { core::slice::from_raw_parts_mut(self.mem.as_mut_ptr().cast::<u8>(), len) }
    }

    pub fn state(&mut self) -> &mut Deflate {
        // SAFETY: the bytes were only written through the state handed out
        // by `from_zeroed` or an earlier `from_bytes_mut`.
        unsafe { Deflate::from_bytes_mut(self.bytes()) }.expect("aligned and long enough")
    }
}

/// Encodes `data` feeding `in_chunk` bytes and offering `out_chunk`
/// bytes of output per call, finishing with the last chunk.
pub fn deflate_chunked(
    format: Format,
    level: Level,
    data: &[u8],
    in_chunk: usize,
    out_chunk: usize,
) -> Vec<u8> {
    let mut e = Encoder::new(format, level, CpuFeatures::compile_time());
    let mut out = Vec::new();
    let mut buf = vec![0u8; out_chunk];
    let mut pos = 0;
    let mut calls = 0usize;
    loop {
        let end = (pos + in_chunk).min(data.len());
        let p = e
            .state()
            .deflate(&data[pos..end], &mut buf, flush_if(end == data.len()))
            .expect("encoding never fails on a reset state");
        out.extend_from_slice(&buf[..p.produced]);
        pos += p.consumed;
        calls += 1;
        assert!(calls < 50_000_000, "no progress");
        match p.status {
            Status::Done => {
                assert_eq!(pos, data.len());
                return out;
            }
            Status::NeedInput => assert_eq!(pos, end, "NeedInput with input left"),
            Status::NeedOutput => assert_eq!(p.produced, out_chunk),
        }
    }
}

/// Encodes a whole input in one call per 64 KiB of output.
pub fn deflate_all(format: Format, level: Level, data: &[u8]) -> Vec<u8> {
    deflate_chunked(format, level, data, data.len(), 1 << 16)
}
