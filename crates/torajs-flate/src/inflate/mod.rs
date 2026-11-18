//! Streaming DEFLATE decoder (RFC 1951).
//!
//! [`Inflate`] is a fixed-size state of plain integers that lives in
//! memory the caller provides: [`Inflate::from_zeroed`] borrows it from
//! zeroed bytes, [`Inflate::from_bytes_mut`] borrows it again later.
//! Input and output chunk boundaries may fall anywhere, down to a single
//! byte; the decoder keeps its own 32 KiB window, so the caller may reuse
//! the output buffer between calls.
//!
//! ```
//! use torajs_flate::cpu::CpuFeatures;
//! use torajs_flate::inflate::{Inflate, Status};
//! use torajs_flate::{Flush, Format};
//!
//! // a stored block holding "abc" (RFC 1951 §3.2.4)
//! let input = [0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c'];
//!
//! let mut mem = vec![0u64; Inflate::SIZE.div_ceil(8)];
//! // SAFETY: a `u64` buffer viewed as bytes of the same length.
//! let bytes = unsafe {
//!     core::slice::from_raw_parts_mut(mem.as_mut_ptr().cast::<u8>(), mem.len() * 8)
//! };
//! // SAFETY: `bytes` is zeroed, 8-byte aligned and at least `SIZE` long.
//! let d = unsafe { Inflate::from_zeroed(bytes) };
//! d.reset(Format::Raw, CpuFeatures::compile_time());
//!
//! let mut out = [0u8; 16];
//! let p = d.inflate(&input, &mut out, Flush::Finish)?;
//! assert_eq!(p.status, Status::Done);
//! assert_eq!(&out[..p.produced], b"abc");
//! # Ok::<(), torajs_flate::inflate::InflateError>(())
//! ```

mod bits;
mod container;
mod dynamic;
mod fast;
mod huffman;
mod state;

use core::fmt;

use crate::cpu::CpuFeatures;
use crate::{Flush, Format};
use huffman::{DIST_ENOUGH, LITLEN_ENOUGH, PRECODE_ENOUGH};

pub(crate) const WINDOW: usize = 1 << 15;
const LENS: usize = 288 + 32;
const SCALARS: usize = 12;

/// The decoder state.
///
/// `#[repr(C)]` with integer fields only and no padding: every byte
/// pattern is a value of this type, and all-zero bytes are a valid
/// instance that has not been [`reset`](Inflate::reset) yet. Both are
/// part of the crate's semver contract, as is [`Inflate::SIZE`] being
/// the exact size. An instance is about 44 KiB, so the crate offers no
/// constructor that returns one by value.
///
/// See the [module documentation](crate::inflate) for an example.
#[repr(C)]
pub struct Inflate {
    bitbuf: u64,
    litlen: [u32; LITLEN_ENOUGH],
    dist: [u32; DIST_ENOUGH],
    precode: [u32; PRECODE_ENOUGH],
    bitcnt: u32,
    // circular window: next write index and number of valid bytes
    wnext: u32,
    whave: u32,
    // pending match length, or bytes left in a stored block
    length: u32,
    distance: u32,
    // progress through the code lengths of a dynamic header
    counter: u32,
    nlen: u32,
    ndist: u32,
    nprecode: u32,
    check: u32,
    total: u32,
    cpu: u32,
    window: [u8; WINDOW],
    lens: [u8; LENS],
    stage: u8,
    format: u8,
    last: u8,
    error: u8,
    litlen_bits: u8,
    dist_bits: u8,
    precode_bits: u8,
    _pad: u8,
}

const _: () = {
    let fields =
        8 + 4 * (LITLEN_ENOUGH + DIST_ENOUGH + PRECODE_ENOUGH + SCALARS) + WINDOW + LENS + 8;
    assert!(size_of::<Inflate>() == fields);
    assert!(size_of::<Inflate>() == Inflate::SIZE);
    assert!(align_of::<Inflate>() <= 8);
};

/// How far a call got.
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

/// Why a call to [`Inflate::inflate`] returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// All input was consumed and the stream has not ended.
    NeedInput,
    /// The output buffer is full and more output may follow.
    NeedOutput,
    /// The end of the stream was reached.
    Done,
}

/// A malformed or truncated stream.
///
/// Once a call returns an error, every later call returns the same error
/// without reading input or writing output, until
/// [`reset`](Inflate::reset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InflateError {
    /// The state was never [`reset`](Inflate::reset).
    NotReset,
    /// A block header names block type 3.
    InvalidBlockType,
    /// A stored block's `LEN` is not the complement of its `NLEN`.
    StoredLengthMismatch,
    /// A dynamic header declares more than 286 literal/length codes or
    /// more than 30 distance codes.
    InvalidCodeCounts,
    /// The code lengths of a dynamic block do not form a usable code:
    /// over-subscribed or incomplete, a repeat with nothing to repeat or
    /// past the end, or no end-of-block code.
    InvalidCodeLengths,
    /// A literal/length code 286 or 287, or a distance code 30 or 31.
    InvalidSymbol,
    /// A match reaches back before the start of the stream.
    DistanceTooFar,
    /// The input ended before the stream did.
    UnexpectedEnd,
    /// A zlib header with a compression method other than 8, a window
    /// over 32 KiB or a bad check value, or a gzip header with a wrong
    /// magic number, method or reserved flag.
    InvalidHeader,
    /// A zlib header that asks for a preset dictionary.
    PresetDictionary,
    /// A gzip header whose CRC-16 (`FHCRC`) does not match.
    HeaderChecksumMismatch,
    /// The Adler-32 (zlib) or CRC-32 (gzip) of the output does not match
    /// the trailer.
    ChecksumMismatch,
    /// The gzip trailer's length (`ISIZE`) does not match the output.
    LengthMismatch,
    /// Input follows the end of the stream: data after the last raw
    /// block, the zlib checksum or the gzip member.
    TrailingData,
}

impl InflateError {
    const ALL: [InflateError; 14] = [
        InflateError::NotReset,
        InflateError::InvalidBlockType,
        InflateError::StoredLengthMismatch,
        InflateError::InvalidCodeCounts,
        InflateError::InvalidCodeLengths,
        InflateError::InvalidSymbol,
        InflateError::DistanceTooFar,
        InflateError::UnexpectedEnd,
        InflateError::InvalidHeader,
        InflateError::PresetDictionary,
        InflateError::HeaderChecksumMismatch,
        InflateError::ChecksumMismatch,
        InflateError::LengthMismatch,
        InflateError::TrailingData,
    ];

    fn code(self) -> u8 {
        self as u8 + 1
    }

    fn from_code(code: u8) -> Self {
        match Self::ALL.get(usize::from(code.wrapping_sub(1))) {
            Some(&e) => e,
            None => InflateError::NotReset,
        }
    }
}

impl fmt::Display for InflateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            InflateError::NotReset => "decoder state was never reset",
            InflateError::InvalidBlockType => "invalid deflate block type",
            InflateError::StoredLengthMismatch => {
                "stored block length does not match its complement"
            }
            InflateError::InvalidCodeCounts => "too many length or distance codes",
            InflateError::InvalidCodeLengths => "invalid huffman code lengths",
            InflateError::InvalidSymbol => "invalid length or distance symbol",
            InflateError::DistanceTooFar => "match distance too far back",
            InflateError::UnexpectedEnd => "compressed stream ended early",
            InflateError::InvalidHeader => "invalid zlib or gzip header",
            InflateError::PresetDictionary => "preset dictionaries are not supported",
            InflateError::HeaderChecksumMismatch => "gzip header checksum mismatch",
            InflateError::ChecksumMismatch => "checksum mismatch",
            InflateError::LengthMismatch => "gzip length mismatch",
            InflateError::TrailingData => "data after the end of the compressed stream",
        })
    }
}

impl core::error::Error for InflateError {}

/// Memory handed to [`Inflate::from_bytes_mut`] is shorter than
/// [`Inflate::SIZE`] or not 8-byte aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayoutError;

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("buffer too short or misaligned for a decoder state")
    }
}

impl core::error::Error for LayoutError {}

fn fits(bytes: &[u8]) -> bool {
    bytes.len() >= Inflate::SIZE && bytes.as_ptr().cast::<Inflate>().is_aligned()
}

impl Inflate {
    /// The size of the state in bytes.
    pub const SIZE: usize = 44_640;

    /// Borrows a fresh state from zeroed memory. Call
    /// [`reset`](Inflate::reset) before decoding.
    ///
    /// # Safety
    ///
    /// `bytes` must be at least [`SIZE`](Inflate::SIZE) long, start at an
    /// address aligned to 8, and its first `SIZE` bytes must be zero.
    /// Debug builds assert all three.
    #[allow(unsafe_code)]
    pub unsafe fn from_zeroed(bytes: &mut [u8]) -> &mut Self {
        debug_assert!(fits(bytes));
        debug_assert!(bytes.iter().take(Self::SIZE).all(|&b| b == 0));
        // SAFETY: the caller guarantees length and alignment; the type is
        // `repr(C)` with integer fields and no padding, so any bytes are a
        // value of it, and the borrow of `bytes` is moved into the result.
        unsafe { &mut *bytes.as_mut_ptr().cast::<Self>() }
    }

    /// Borrows again a state that an earlier
    /// [`from_zeroed`](Inflate::from_zeroed) or `from_bytes_mut` handed
    /// out, for example across calls through a foreign-function boundary
    /// that only keeps the raw bytes.
    ///
    /// # Errors
    ///
    /// [`LayoutError`] when `bytes` is shorter than
    /// [`SIZE`](Inflate::SIZE) or does not start at an address aligned
    /// to 8.
    ///
    /// # Safety
    ///
    /// Since the last `from_zeroed` or `from_bytes_mut` on these bytes,
    /// they must have been written only through the `Inflate` it
    /// returned.
    #[allow(unsafe_code)]
    pub unsafe fn from_bytes_mut(bytes: &mut [u8]) -> Result<&mut Self, LayoutError> {
        if !fits(bytes) {
            return Err(LayoutError);
        }
        // SAFETY: length and alignment checked above; the type is
        // `repr(C)` with integer fields and no padding, so any bytes are a
        // value of it, and the borrow of `bytes` is moved into the result.
        Ok(unsafe { &mut *bytes.as_mut_ptr().cast::<Self>() })
    }

    /// Starts a new stream in `format`, from any state, including one
    /// that returned an error. `cpu` selects hardware paths for the
    /// checksums (the gzip CRC-32).
    pub fn reset(&mut self, format: Format, cpu: CpuFeatures) {
        self.bitbuf = 0;
        self.bitcnt = 0;
        self.wnext = 0;
        self.whave = 0;
        self.length = 0;
        self.distance = 0;
        self.counter = 0;
        self.nlen = 0;
        self.ndist = 0;
        self.nprecode = 0;
        self.check = container::initial_check(format);
        self.total = 0;
        self.cpu = cpu.to_bits();
        self.format = container::format_code(format);
        self.last = 0;
        self.error = 0;
        self.litlen_bits = 0;
        self.dist_bits = 0;
        self.precode_bits = 0;
        self.stage = container::first_stage(format);
    }

    /// Decodes from `input` into `output`.
    ///
    /// Returns when the stream ends ([`Status::Done`]), when all input is
    /// consumed ([`Status::NeedInput`]), or when `output` is full
    /// ([`Status::NeedOutput`]). [`Flush::Finish`] says no input follows
    /// `input`: running out of it before the end of the stream is then an
    /// error instead of `NeedInput`.
    ///
    /// # Errors
    ///
    /// [`InflateError`] for a malformed stream, a checksum or length that
    /// does not match, input after the end of the stream (including any
    /// call with input once the stream has ended), or with
    /// [`Flush::Finish`], a truncated stream. The error sticks: later calls
    /// return it again until [`reset`](Inflate::reset).
    pub fn inflate(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        flush: Flush,
    ) -> Result<Progress, InflateError> {
        if self.error != 0 {
            return Err(InflateError::from_code(self.error));
        }
        let finish = flush == Flush::Finish;
        let (consumed, produced, r) = state::run(self, input, output, finish);
        if let Some(out) = output.get(..produced) {
            self.remember(out);
        }
        match r {
            Ok(status) => Ok(Progress {
                consumed,
                produced,
                status,
            }),
            Err(e) => {
                self.error = e.code();
                Err(e)
            }
        }
    }

    /// Whether the end of the stream has been reached.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.stage == state::DONE
    }

    /// Appends this call's output to the window.
    fn remember(&mut self, out: &[u8]) {
        let n = out.len();
        if n >= WINDOW {
            self.window.copy_from_slice(&out[n - WINDOW..]);
            self.wnext = 0;
            self.whave = WINDOW as u32;
            return;
        }
        let wnext = self.wnext as usize & (WINDOW - 1);
        let first = n.min(WINDOW - wnext);
        let (head, tail) = out.split_at(first);
        self.window[wnext..wnext + first].copy_from_slice(head);
        self.window[..tail.len()].copy_from_slice(tail);
        self.wnext = ((wnext + n) & (WINDOW - 1)) as u32;
        self.whave = (self.whave as usize + n).min(WINDOW) as u32;
    }
}

impl fmt::Debug for Inflate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Inflate")
            .field("format", &state::format_name(self.format))
            .field("stage", &state::stage_name(self.stage))
            .finish_non_exhaustive()
    }
}
