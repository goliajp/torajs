//! Dependency-free DEFLATE decoding and checksums for `no_std` targets.
//!
//! The crate has no dependencies and never allocates. A decoder state is
//! a fixed-size block of plain integers in memory the caller provides,
//! and input and output are caller-supplied slices. The one external
//! effect, which CPU instructions are available, is passed in by the
//! caller as a [`CpuFeatures`](cpu::CpuFeatures) value.
//!
//! # Modules
//!
//! | module | contents |
//! |---|---|
//! | [`inflate`] | [`Inflate`](inflate::Inflate), a streaming decoder of raw DEFLATE (RFC 1951), zlib (RFC 1950) and gzip (RFC 1952) streams |
//! | [`crc32`] | CRC-32 as used by gzip, portable and on the AArch64 CRC32 instructions |
//! | [`adler32`] | Adler-32 (RFC 1950) |
//! | [`cpu`] | [`CpuFeatures`](cpu::CpuFeatures), the hardware capabilities a caller vouches for |
//!
//! # Example
//!
//! ```
//! use torajs_flate::cpu::CpuFeatures;
//! use torajs_flate::inflate::{Inflate, Status};
//! use torajs_flate::{Flush, Format, crc32};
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
//! making progress. An error sticks until the state is reset.
//!
//! # `unsafe`
//!
//! The crate root denies `unsafe_code` and every module except two
//! forbids it. Unsafe code exists in the AArch64 CRC-32 routine, reached
//! only through a [`CpuFeatures`](cpu::CpuFeatures) value that vouches for
//! the CRC32 instructions, and in [`Inflate::from_zeroed`] and
//! [`Inflate::from_bytes_mut`], which reinterpret caller memory as a
//! decoder state. [`cpu::CpuFeatures::with`] is an `unsafe fn` as a
//! caller contract: the caller vouches that the CPU has the feature.
//!
//! [`Inflate::from_zeroed`]: inflate::Inflate::from_zeroed
//! [`Inflate::from_bytes_mut`]: inflate::Inflate::from_bytes_mut

#![no_std]
#![deny(unsafe_code)]

#[cfg(test)]
extern crate std;

pub mod adler32;
pub mod cpu;
pub mod crc32;
pub mod inflate;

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

// the README's examples compile and run with the crate's doctests
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
