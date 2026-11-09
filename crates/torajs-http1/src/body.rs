//! Reading a body by its framing: a byte count, the chunked coding
//! (RFC 9112 §7.1) or the end of the connection.

use alloc::vec::Vec;

use crate::{BodyKind, Error, Limits, Progress};

/// Takes a body in pieces as they arrive and appends its content.
///
/// ```
/// use torajs_http1::{BodyDecoder, BodyKind, Progress};
///
/// let mut body = BodyDecoder::new(BodyKind::Chunked);
/// let mut out = Vec::new();
/// assert_eq!(body.decode(b"4\r\nWiki\r\n5;ext=1\r\npe", &mut out)?, Progress::Incomplete);
/// let done = body.decode(b"dia\r\n0\r\nExpires: never\r\n\r\nGET", &mut out)?;
/// assert_eq!(done, Progress::Complete { consumed: 26, value: () });
/// assert_eq!(out, b"Wikipedia");
/// # Ok::<(), torajs_http1::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyDecoder {
    state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Length(u64),
    Chunked(Chunked),
    UntilClose,
    Done,
    Failed(Error),
}

/// Where the chunked decoder stands; `size` is the chunk being read,
/// `ext_len` the bytes of its extensions so far and `trailer_len` those
/// of the trailer section, each bounded by its `max_`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Chunked {
    at: At,
    size: u64,
    ext_len: usize,
    trailer_len: usize,
    max_ext_len: usize,
    max_trailer_len: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    /// In the hexadecimal size; `digits` says whether one was seen.
    Size {
        digits: bool,
    },
    /// Whitespace after the size, before `;` or CR.
    SizeWs,
    /// A chunk extension, skipped up to CR.
    Ext,
    SizeLf,
    /// `size` bytes of data still to come.
    Data,
    DataCr,
    DataLf,
    /// The start of a trailer line or of the final empty line.
    TrailerStart,
    TrailerLine,
    TrailerLf,
    EndLf,
}

impl BodyDecoder {
    /// A decoder for a body framed as `kind`, under [`Limits::new`].
    pub fn new(kind: BodyKind) -> BodyDecoder {
        BodyDecoder::with_limits(kind, &Limits::new())
    }

    /// A decoder for a body framed as `kind` that reads a chunked body's
    /// extensions and trailer fields up to the bounds of `limits`.
    pub fn with_limits(kind: BodyKind, limits: &Limits) -> BodyDecoder {
        let state = match kind {
            BodyKind::Length(0) => State::Done,
            BodyKind::Length(n) => State::Length(n),
            BodyKind::Chunked => State::Chunked(Chunked {
                at: At::Size { digits: false },
                size: 0,
                ext_len: 0,
                trailer_len: 0,
                max_ext_len: limits.max_chunk_ext_len,
                max_trailer_len: limits.max_trailer_len,
            }),
            BodyKind::UntilClose => State::UntilClose,
        };
        BodyDecoder { state }
    }

    /// Whether the whole body has been read.
    pub fn is_done(&self) -> bool {
        self.state == State::Done
    }

    /// Read from `input`, appending the body's content to `out`.
    ///
    /// [`Progress::Incomplete`] means every byte of `input` was taken and
    /// the body goes on. [`Progress::Complete`] means the body ended after
    /// `consumed` bytes; what follows belongs to the next message. Chunk
    /// extensions and trailer fields are read past and dropped, up to the
    /// bounds the decoder was made with ([`Error::ChunkExtensionTooLarge`],
    /// [`Error::TrailersTooLarge`]). After an error every later call
    /// answers the same error.
    pub fn decode(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<Progress<()>, Error> {
        let result = match &mut self.state {
            State::Done => Ok(Progress::Complete {
                consumed: 0,
                value: (),
            }),
            State::Failed(e) => Err(*e),
            State::UntilClose => {
                out.extend_from_slice(input);
                Ok(Progress::Incomplete)
            }
            State::Length(left) => {
                let take = usize::try_from(*left).map_or(input.len(), |l| l.min(input.len()));
                out.extend_from_slice(&input[..take]);
                *left -= take as u64;
                if *left == 0 {
                    Ok(Progress::Complete {
                        consumed: take,
                        value: (),
                    })
                } else {
                    Ok(Progress::Incomplete)
                }
            }
            State::Chunked(c) => c.decode(input, out),
        };
        match result {
            Ok(Progress::Complete { .. }) => self.state = State::Done,
            Err(e) => self.state = State::Failed(e),
            Ok(Progress::Incomplete) => {}
        }
        result
    }

    /// The connection has ended: fine for a body read to the end of the
    /// connection or already complete, [`Error::BodyTruncated`] otherwise.
    pub fn finish(&self) -> Result<(), Error> {
        match self.state {
            State::Done | State::UntilClose => Ok(()),
            State::Failed(e) => Err(e),
            State::Length(_) | State::Chunked(_) => Err(Error::BodyTruncated),
        }
    }
}

impl Chunked {
    fn decode(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<Progress<()>, Error> {
        let mut i = 0;
        while i < input.len() {
            if self.at == At::Data {
                let left = input.len() - i;
                let take = usize::try_from(self.size).map_or(left, |s| s.min(left));
                out.extend_from_slice(&input[i..i + take]);
                self.size -= take as u64;
                i += take;
                if self.size == 0 {
                    self.at = At::DataCr;
                }
                continue;
            }
            let b = input[i];
            i += 1;
            let prev = self.at;
            self.at = match (self.at, b) {
                (At::Size { .. }, b) if b.is_ascii_hexdigit() => {
                    let d = u64::from(char::from(b).to_digit(16).unwrap_or(0));
                    self.size = self
                        .size
                        .checked_mul(16)
                        .and_then(|s| s.checked_add(d))
                        .ok_or(Error::InvalidChunkSize)?;
                    At::Size { digits: true }
                }
                (At::Size { digits: true }, b' ' | b'\t') | (At::SizeWs, b' ' | b'\t') => {
                    At::SizeWs
                }
                (At::Size { digits: true } | At::SizeWs, b';') => At::Ext,
                (At::Size { digits: true } | At::SizeWs | At::Ext, b'\r') => At::SizeLf,
                (At::Size { .. } | At::SizeWs, _) => return Err(Error::InvalidChunkSize),
                (At::Ext, b'\n') => return Err(Error::InvalidChunk),
                (At::Ext, _) => At::Ext,
                (At::SizeLf, b'\n') if self.size == 0 => At::TrailerStart,
                (At::SizeLf, b'\n') => At::Data,
                (At::DataCr, b'\r') => At::DataLf,
                (At::DataLf, b'\n') => At::Size { digits: false },
                (At::TrailerStart, b'\r') => At::EndLf,
                (At::TrailerLine, b'\r') => At::TrailerLf,
                (At::TrailerStart | At::TrailerLine, b'\n') => return Err(Error::InvalidChunk),
                (At::TrailerStart | At::TrailerLine, _) => At::TrailerLine,
                (At::TrailerLf, b'\n') => At::TrailerStart,
                (At::EndLf, b'\n') => {
                    return Ok(Progress::Complete {
                        consumed: i,
                        value: (),
                    });
                }
                (At::SizeLf | At::DataCr | At::DataLf | At::TrailerLf | At::EndLf, _) => {
                    return Err(Error::InvalidChunk);
                }
                (At::Data, _) => unreachable!("data is copied above"),
            };
            self.count(prev)?;
        }
        Ok(Progress::Incomplete)
    }

    /// Count the byte that moved the decoder from `prev` to `self.at`
    /// against the bound on what is read past: one chunk's extensions
    /// (`;` included, the CR that ends them not), or a trailer line with
    /// its CRLF.
    fn count(&mut self, prev: At) -> Result<(), Error> {
        match (prev, self.at) {
            (At::Ext, At::Ext) => self.ext_len += 1,
            (_, At::Ext) => self.ext_len = 1,
            (_, At::TrailerLine | At::TrailerLf) | (At::TrailerLf, At::TrailerStart) => {
                self.trailer_len += 1;
            }
            _ => return Ok(()),
        }
        if self.ext_len > self.max_ext_len {
            Err(Error::ChunkExtensionTooLarge)
        } else if self.trailer_len > self.max_trailer_len {
            Err(Error::TrailersTooLarge)
        } else {
            Ok(())
        }
    }
}
