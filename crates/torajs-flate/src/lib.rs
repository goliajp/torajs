//! Dependency-free DEFLATE compression, decompression and checksums for
//! `no_std` targets.
//!
//! The crate has no dependencies and never allocates. An encoder or
//! decoder state is a fixed-size block of plain integers in memory the
//! caller provides, and input and output are caller-supplied slices. The
//! one external effect, which CPU instructions are available, is passed
//! in by the caller as a [`CpuFeatures`](cpu::CpuFeatures) value.
//!
//! # Modules
//!
//! | module | contents |
//! |---|---|
//! | [`inflate`] | [`Inflate`](inflate::Inflate), a streaming decoder of raw DEFLATE (RFC 1951), zlib (RFC 1950) and gzip (RFC 1952) streams |
//! | [`deflate`] | [`Deflate`](deflate::Deflate), a streaming encoder of the same three formats, at [`Level`](deflate::Level) 0 to 9 |
//! | [`crc32`] | CRC-32 as used by gzip, portable and on the AArch64 CRC32 instructions |
//! | [`adler32`] | Adler-32 (RFC 1950) |
//! | [`cpu`] | [`CpuFeatures`](cpu::CpuFeatures), the hardware capabilities a caller vouches for |
//!
//! # Example
//!
//! ```
//! use torajs_flate::cpu::CpuFeatures;
//! use torajs_flate::inflate::Inflate;
//! use torajs_flate::{Flush, Format, Status, crc32};
//!
//! // a final stored block holding "abc"
//! let input = [0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c'];
//! let cpu = CpuFeatures::compile_time();
//!
//! let mut mem = vec![0u64; Inflate::SIZE.div_ceil(8)];
//! // SAFETY: a `u64` buffer viewed as bytes of the same length.
//! let bytes = unsafe {
//!     core::slice::from_raw_parts_mut(mem.as_mut_ptr().cast::<u8>(), mem.len() * 8)
//! };
//! // SAFETY: `bytes` is zeroed, 8-byte aligned and at least `SIZE` long.
//! let d = unsafe { Inflate::from_zeroed(bytes) };
//! d.reset(Format::Raw, cpu);
//!
//! let mut out = [0u8; 8];
//! let p = d.inflate(&input, &mut out, Flush::Finish)?;
//! assert_eq!(p.status, Status::Done);
//! assert_eq!(crc32::crc32(cpu, &out[..p.produced]), crc32::crc32(cpu, b"abc"));
//! # Ok::<(), torajs_flate::inflate::InflateError>(())
//! ```
//!
//! # Malformed input
//!
//! Every malformed or truncated stream is answered with an error; no
//! input makes the decoder panic, index out of bounds or loop without
//! making progress. The encoder accepts any input. An error sticks until
//! the state is reset.
//!
//! # `unsafe`
//!
//! The crate root denies `unsafe_code` and every module except three
//! forbids it. Unsafe code exists in the AArch64 CRC-32 routine, reached
//! only through a [`CpuFeatures`](cpu::CpuFeatures) value that vouches for
//! the CRC32 instructions, and in the `from_zeroed` and `from_bytes_mut`
//! functions of [`Inflate`] and [`Deflate`], which reinterpret caller
//! memory as a state. [`cpu::CpuFeatures::with`] is an `unsafe fn` as a
//! caller contract: the caller vouches that the CPU has the feature.
//!
//! [`Inflate`]: inflate::Inflate
//! [`Deflate`]: deflate::Deflate

#![no_std]
#![deny(unsafe_code)]

#[cfg(test)]
extern crate std;

pub mod adler32;
pub mod cpu;
pub mod crc32;
pub mod deflate;
pub mod inflate;

use core::fmt;

/// The framing around the DEFLATE data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Format {
    /// Bare DEFLATE blocks (RFC 1951), no header or checksum.
    Raw,
    /// The zlib format (RFC 1950): a two-byte header and an Adler-32
    /// trailer. Preset dictionaries are rejected.
    Zlib,
    /// A single gzip member (RFC 1952): a header with optional fields and
    /// a CRC-32 and length trailer.
    Gzip,
}

/// Whether more input follows the input passed to a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Flush {
    /// More input may follow in later calls.
    More,
    /// No input follows: the stream must end within this input.
    Finish,
}

/// How far a call to [`Inflate::inflate`](inflate::Inflate::inflate) or
/// [`Deflate::deflate`](deflate::Deflate::deflate) got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
#[non_exhaustive]
pub struct Progress {
    /// Input bytes consumed. Unconsumed input must be passed again.
    pub consumed: usize,
    /// Output bytes written at the start of the output buffer.
    pub produced: usize,
    /// Why the call returned.
    pub status: Status,
}

/// Why a call returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// All input was consumed and the stream has not ended.
    NeedInput,
    /// The output buffer is full and more output may follow.
    NeedOutput,
    /// The end of the stream was reached and all of its output written.
    Done,
}

/// Memory handed to a `from_bytes_mut` function is shorter than the
/// state's `SIZE` or not 8-byte aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayoutError;

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("buffer too short or misaligned for the state")
    }
}

impl core::error::Error for LayoutError {}

// the README's examples compile and run with the crate's doctests
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
