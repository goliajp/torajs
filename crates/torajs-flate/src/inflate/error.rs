//! The decoder's error type and its one-byte encoding in the state.

use core::fmt;

/// A malformed or truncated stream.
///
/// Once a call returns an error, every later call returns the same error
/// without reading input or writing output, until
/// [`reset`](super::Inflate::reset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InflateError {
    /// The state was never [`reset`](super::Inflate::reset).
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

    pub(super) fn code(self) -> u8 {
        self as u8 + 1
    }

    pub(super) fn from_code(code: u8) -> Self {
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
