//! Streaming DEFLATE encoder (RFC 1951).
//!
//! [`Deflate`] is a fixed-size state of plain integers that lives in
//! memory the caller provides: [`Deflate::from_zeroed`] borrows it from
//! zeroed bytes, [`Deflate::from_bytes_mut`] borrows it again later.
//! Input may be split anywhere; the encoder copies it into its own
//! 64 KiB window, so the caller may reuse the input buffer between calls.
//! Matches are found on hash chains: greedily at levels 1 to 3, with one
//! look-ahead search per match at levels 4 to 6, and with lazy evaluation
//! at levels 7 to 9; each block is written as whichever
//! of stored, fixed-Huffman or dynamic-Huffman is shortest.
//!
//! ```
//! use torajs_flate::cpu::CpuFeatures;
//! use torajs_flate::deflate::{Deflate, Level};
//! use torajs_flate::{Flush, Format, Status};
//!
//! let mut mem = vec![0u64; Deflate::SIZE.div_ceil(8)];
//! // SAFETY: a `u64` buffer viewed as bytes of the same length.
//! let bytes = unsafe {
//!     core::slice::from_raw_parts_mut(mem.as_mut_ptr().cast::<u8>(), mem.len() * 8)
//! };
//! // SAFETY: `bytes` is zeroed, 8-byte aligned and at least `SIZE` long.
//! let e = unsafe { Deflate::from_zeroed(bytes) };
//! e.reset(Format::Gzip, Level::DEFAULT, CpuFeatures::compile_time());
//!
//! let mut out = [0u8; 64];
//! let p = e.deflate(b"hello hello hello\n", &mut out, Flush::Finish)?;
//! assert_eq!(p.status, Status::Done);
//! assert_eq!(&out[..2], [0x1f, 0x8b]);
//! # Ok::<(), torajs_flate::deflate::DeflateError>(())
//! ```

mod block;
mod huffman_build;
mod lz77;
mod medium;
mod state;

use core::fmt;

use crate::cpu::CpuFeatures;
use crate::{Flush, Format, LayoutError, Progress, Status};

pub(crate) const WSIZE: usize = 1 << 15;
const WMASK: usize = WSIZE - 1;
const HASH_SIZE: usize = 1 << 15;
const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
const MIN_LOOKAHEAD: usize = MAX_MATCH + MIN_MATCH + 1;
// farthest match distance: keeps a full match's lookahead inside the
// window until the next slide
const MAX_DIST: usize = WSIZE - MIN_LOOKAHEAD;
// symbols per block; with at most 31 bits per symbol in a fixed block,
// the shortest of the three block forms always fits `PENDING`
const SYMS: usize = 1 << 14;
const PENDING: usize = 1 << 16;
const SCALARS: usize = 20;

const _: () = assert!(SYMS * 31 / 8 + 1024 <= PENDING);

const UNSET: u8 = 0;
const RUNNING: u8 = 1;
const DONE: u8 = 2;

const RAW: u8 = 0;
const ZLIB: u8 = 1;
const GZIP: u8 = 2;

const STORED: u8 = 0;
const FAST: u8 = 1;
const SLOW: u8 = 2;
const MEDIUM: u8 = 3;

/// The encoder state.
///
/// `#[repr(C)]` with integer fields only and no padding: every byte
/// pattern is a value of this type, and all-zero bytes are a valid
/// instance that has not been [`reset`](Deflate::reset) yet. Both are
/// part of the crate's semver contract, as is [`Deflate::SIZE`] being
/// the exact size. An instance is about 304 KiB, so the crate offers no
/// constructor that returns one by value.
///
/// See the [module documentation](crate::deflate) for an example.
#[repr(C)]
pub struct Deflate {
    bitbuf: u64,
    // window position being matched, and bytes after it that are filled
    strstart: u32,
    lookahead: u32,
    // window position where the current block starts; negative once
    // the window has slid past it, and a stored block is then not an option
    block_start: i32,
    match_start: u32,
    match_length: u32,
    prev_length: u32,
    prev_match: u32,
    match_available: u32,
    sym_count: u32,
    pend_start: u32,
    pend_end: u32,
    bitcnt: u32,
    check: u32,
    total: u32,
    cpu: u32,
    good: u32,
    lazy: u32,
    nice: u32,
    chain: u32,
    _pad32: u32,
    head: [u16; HASH_SIZE],
    prev: [u16; WSIZE],
    sym_dist: [u16; SYMS],
    window: [u8; 2 * WSIZE],
    sym_lc: [u8; SYMS],
    pending: [u8; PENDING],
    stage: u8,
    format: u8,
    level: u8,
    strategy: u8,
    error: u8,
    finishing: u8,
    _pad: [u8; 2],
}

const _: () = {
    let fields = 8 + 4 * SCALARS + 2 * (HASH_SIZE + WSIZE + SYMS) + 2 * WSIZE + SYMS + PENDING + 8;
    assert!(size_of::<Deflate>() == fields);
    assert!(size_of::<Deflate>() == Deflate::SIZE);
    assert!(align_of::<Deflate>() <= 8);
};

/// A compression level from 0 (stored blocks only) to 9 (smallest
/// output, slowest).
///
/// Levels 1 to 3 and 7 to 9 search for matches with zlib's parameters
/// for the same level. Levels 4 to 6 do not follow zlib: they hash four
/// bytes instead of three, drop three-byte matches, and search once past
/// each match instead of evaluating every position lazily, trading a
/// little output size for speed. The output is valid DEFLATE but not
/// byte-identical to zlib's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Level(u8);

impl Level {
    /// Level 0: stored blocks, no compression.
    pub const NONE: Level = Level(0);
    /// Level 1: the fastest search.
    pub const FASTEST: Level = Level(1);
    /// Level 6: the default of zlib.
    pub const DEFAULT: Level = Level(6);
    /// Level 9: the most thorough search.
    pub const BEST: Level = Level(9);

    /// The level `level`, or `None` above 9.
    #[must_use]
    pub const fn new(level: u8) -> Option<Level> {
        if level <= 9 { Some(Level(level)) } else { None }
    }

    /// The level as a number from 0 to 9.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl Default for Level {
    fn default() -> Self {
        Level::DEFAULT
    }
}

/// A call the encoder cannot serve.
///
/// Once a call returns an error, every later call returns the same error
/// without reading input or writing output, until
/// [`reset`](Deflate::reset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DeflateError {
    /// The state was never [`reset`](Deflate::reset).
    NotReset,
    /// Input was passed after a call with [`Flush::Finish`] consumed all
    /// of its input.
    InputAfterFinish,
}

impl DeflateError {
    fn code(self) -> u8 {
        match self {
            DeflateError::NotReset => 1,
            DeflateError::InputAfterFinish => 2,
        }
    }

    fn from_code(code: u8) -> Self {
        match code {
            2 => DeflateError::InputAfterFinish,
            _ => DeflateError::NotReset,
        }
    }
}

impl fmt::Display for DeflateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DeflateError::NotReset => "encoder state was never reset",
            DeflateError::InputAfterFinish => "input after the stream was finished",
        })
    }
}

impl core::error::Error for DeflateError {}

fn fits(bytes: &[u8]) -> bool {
    bytes.len() >= Deflate::SIZE && bytes.as_ptr().cast::<Deflate>().is_aligned()
}

// good, lazy, nice, chain, strategy: zlib's table, except levels 4 to 6,
// which walk the input as zlib-ng's medium strategy does; levels 4 and 5
// take zlib-ng's parameters, level 6 cuts its chain to a quarter once any
// match is found and stops at 32-byte matches, for zlib-ng's level-6 size
// within one percent at a lower cost
const LEVELS: [(u16, u16, u16, u16, u8); 10] = [
    (0, 0, 0, 0, STORED),
    (4, 4, 8, 4, FAST),
    (4, 5, 16, 8, FAST),
    (4, 6, 32, 32, FAST),
    (4, 12, 32, 24, MEDIUM),
    (8, 16, 32, 32, MEDIUM),
    (4, 16, 32, 128, MEDIUM),
    (8, 32, 128, 256, SLOW),
    (32, 128, 258, 1024, SLOW),
    (32, 258, 258, 4096, SLOW),
];

impl Deflate {
    /// The size of the state in bytes.
    pub const SIZE: usize = 311_392;

    /// Borrows a fresh state from zeroed memory. Call
    /// [`reset`](Deflate::reset) before encoding.
    ///
    /// # Safety
    ///
    /// `bytes` must be at least [`SIZE`](Deflate::SIZE) long, start at an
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
    /// [`from_zeroed`](Deflate::from_zeroed) or `from_bytes_mut` handed
    /// out, for example across calls through a foreign-function boundary
    /// that only keeps the raw bytes.
    ///
    /// # Errors
    ///
    /// [`LayoutError`] when `bytes` is shorter than
    /// [`SIZE`](Deflate::SIZE) or does not start at an address aligned
    /// to 8.
    ///
    /// # Safety
    ///
    /// Since the last `from_zeroed` or `from_bytes_mut` on these bytes,
    /// they must have been written only through the `Deflate` it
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

    /// Starts a new stream in `format` at `level`, from any state,
    /// including one that returned an error. `cpu` selects hardware paths
    /// for the checksums (the gzip CRC-32). The zlib or gzip header is
    /// written out by the next call to [`deflate`](Deflate::deflate).
    pub fn reset(&mut self, format: Format, level: Level, cpu: CpuFeatures) {
        let (good, lazy, nice, chain, strategy) = LEVELS[usize::from(level.0) % LEVELS.len()];
        self.bitbuf = 0;
        self.strstart = 0;
        self.lookahead = 0;
        self.block_start = 0;
        self.match_start = 0;
        self.match_length = (MIN_MATCH - 1) as u32;
        self.prev_length = (MIN_MATCH - 1) as u32;
        self.prev_match = 0;
        self.match_available = 0;
        self.sym_count = 0;
        self.pend_start = 0;
        self.pend_end = 0;
        self.bitcnt = 0;
        self.total = 0;
        self.cpu = cpu.to_bits();
        self.good = u32::from(good);
        self.lazy = u32::from(lazy);
        self.nice = u32::from(nice);
        self.chain = u32::from(chain);
        self.head.fill(0);
        self.stage = RUNNING;
        self.level = level.0;
        self.strategy = strategy;
        self.error = 0;
        self.finishing = 0;
        let (code, check) = match format {
            Format::Raw => (RAW, 0),
            Format::Zlib => (ZLIB, 1),
            Format::Gzip => (GZIP, 0),
        };
        self.format = code;
        self.check = check;
        self.write_header();
    }

    /// Encodes `input` into `output`.
    ///
    /// Returns when all input is consumed ([`Status::NeedInput`]), when
    /// `output` is full ([`Status::NeedOutput`]; call again with the
    /// input not consumed and more room), or with [`Flush::Finish`], when
    /// the whole stream including its trailer has been written
    /// ([`Status::Done`]). With [`Flush::More`] the encoder keeps up to a
    /// window of input and a block of pending output to itself; only
    /// [`Flush::Finish`] guarantees all of it comes out.
    ///
    /// # Errors
    ///
    /// [`DeflateError`] for a state that was never reset, or for input
    /// after a call with [`Flush::Finish`] consumed all of its input. The
    /// error sticks: later calls return it again until
    /// [`reset`](Deflate::reset).
    pub fn deflate(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        flush: Flush,
    ) -> Result<Progress, DeflateError> {
        if self.error != 0 {
            return Err(DeflateError::from_code(self.error));
        }
        let r = self.run(input, output, flush);
        if let Err(e) = r {
            self.error = e.code();
        }
        r
    }

    fn run(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        flush: Flush,
    ) -> Result<Progress, DeflateError> {
        if self.stage != RUNNING && self.stage != DONE {
            return Err(DeflateError::NotReset);
        }
        let (mut ip, mut op) = (0, 0);
        loop {
            op += self.drain(output.get_mut(op..).unwrap_or_default());
            let status = if self.pend_start != self.pend_end {
                Some(Status::NeedOutput)
            } else if self.stage == DONE {
                Some(Status::Done)
            } else {
                None
            };
            if self.finishing != 0 && ip < input.len() {
                return Err(DeflateError::InputAfterFinish);
            }
            if let Some(status) = status {
                return Ok(Progress {
                    consumed: ip,
                    produced: op,
                    status,
                });
            }
            ip += self.fill(input.get(ip..).unwrap_or_default());
            if flush == Flush::Finish && ip == input.len() {
                self.finishing = 1;
            }
            if !lz77::compress(self) && ip == input.len() {
                return Ok(Progress {
                    consumed: ip,
                    produced: op,
                    status: Status::NeedInput,
                });
            }
        }
    }

    /// Whether the whole stream, trailer included, has been written out.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.stage == DONE && self.pend_start == self.pend_end
    }

    /// The compression level of the current stream.
    #[must_use]
    pub fn level(&self) -> Level {
        Level(self.level % 10)
    }
}

impl fmt::Debug for Deflate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let format = match self.format {
            RAW => "raw",
            ZLIB => "zlib",
            GZIP => "gzip",
            _ => "invalid",
        };
        let stage = match self.stage {
            UNSET => "unset",
            RUNNING => "running",
            DONE => "done",
            _ => "invalid",
        };
        f.debug_struct("Deflate")
            .field("format", &format)
            .field("level", &self.level)
            .field("stage", &stage)
            .finish_non_exhaustive()
    }
}
