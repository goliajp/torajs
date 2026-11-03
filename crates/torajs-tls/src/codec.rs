//! The TLS presentation language on the wire (RFC 8446 §3).
//!
//! Numbers are big-endian, `uint24` included. A variable-length vector
//! `<floor..ceiling>` is its content preceded by a length prefix of the
//! smallest width that holds `ceiling`: one byte up to 2^8 - 1, two up to
//! 2^16 - 1, three up to 2^24 - 1 (§3.4). [`Reader`] reads them out of a
//! borrowed input without copying; [`Writer`] writes them into a buffer
//! the caller owns. Bounds tighter than the prefix allows, such as the
//! `<1..2^8-1>` of a cipher suite list's floor, are for the caller to
//! check.
//!
//! ```
//! use torajs_tls::codec::{Reader, Writer};
//!
//! let mut buf = [0u8; 16];
//! let mut w = Writer::new(&mut buf);
//! w.put_u16(0x0304)?;
//! w.put_u8_prefixed(|w| w.put_bytes(b"h2"))?;
//! assert_eq!(w.written(), &[0x03, 0x04, 0x02, b'h', b'2']);
//!
//! let mut r = Reader::new(w.written());
//! assert_eq!(r.read_u16()?, 0x0304);
//! assert_eq!(r.read_u8_prefixed()?, b"h2");
//! r.finish()?;
//! # Ok::<(), torajs_tls::Error>(())
//! ```

use core::fmt;

use crate::error::Error;

mod writer;

pub use writer::Writer;

/// Splits the first handshake message off `input`: the message with its
/// four-byte header (`msg_type`, `uint24 length`, §4), and the bytes after
/// it. `None` when `input` does not yet hold the whole message, as when
/// a message spans records; the caller then appends the next record's
/// content and tries again.
///
/// ```
/// use torajs_tls::codec::split_handshake_message;
///
/// let content = [8, 0, 0, 2, 0, 0, 11, 0, 0];
/// let (message, rest) =
///     split_handshake_message(&content).ok_or(torajs_tls::Error::DecodeError)?;
/// assert_eq!(message, [8, 0, 0, 2, 0, 0]);
/// assert_eq!(split_handshake_message(rest), None);
/// # Ok::<(), torajs_tls::Error>(())
/// ```
#[must_use]
pub fn split_handshake_message(input: &[u8]) -> Option<(&[u8], &[u8])> {
    let &[_, a, b, c, ..] = input else {
        return None;
    };
    let len = usize::try_from(u32::from_be_bytes([0, a, b, c])).ok()?;
    input.split_at_checked(len.checked_add(4)?)
}

/// A cursor over encoded input.
///
/// Every read either returns the value and moves past it, or fails with
/// [`Error::DecodeError`] and leaves the cursor where it was.
#[derive(Clone)]
pub struct Reader<'a> {
    rest: &'a [u8],
}

impl fmt::Debug for Reader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reader")
            .field("remaining", &self.rest.len())
            .finish()
    }
}

impl<'a> Reader<'a> {
    /// A reader positioned at the start of `input`.
    #[must_use]
    pub const fn new(input: &'a [u8]) -> Self {
        Reader { rest: input }
    }

    /// Number of bytes not read yet.
    #[must_use]
    pub const fn remaining(&self) -> usize {
        self.rest.len()
    }

    /// Whether every byte has been read.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }

    /// Succeeds when every byte has been read.
    ///
    /// # Errors
    ///
    /// [`Error::DecodeError`] when bytes are left over.
    pub fn finish(self) -> Result<(), Error> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(Error::DecodeError)
        }
    }

    /// Reads the next `len` bytes.
    ///
    /// # Errors
    ///
    /// [`Error::DecodeError`] when fewer than `len` bytes remain.
    pub fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], Error> {
        let (head, tail) = self.rest.split_at_checked(len).ok_or(Error::DecodeError)?;
        self.rest = tail;
        Ok(head)
    }

    /// Reads the next `N` bytes as an array, for fixed-length fields such
    /// as a 32-byte `Random`.
    ///
    /// # Errors
    ///
    /// [`Error::DecodeError`] when fewer than `N` bytes remain.
    pub fn read_array<const N: usize>(&mut self) -> Result<&'a [u8; N], Error> {
        let (head, tail) = self.rest.split_first_chunk().ok_or(Error::DecodeError)?;
        self.rest = tail;
        Ok(head)
    }

    /// Reads a `uint8`.
    ///
    /// # Errors
    ///
    /// [`Error::DecodeError`] at the end of the input.
    pub fn read_u8(&mut self) -> Result<u8, Error> {
        self.read_array::<1>().map(|b| b[0])
    }

    /// Reads a big-endian `uint16`.
    ///
    /// # Errors
    ///
    /// [`Error::DecodeError`] when fewer than 2 bytes remain.
    pub fn read_u16(&mut self) -> Result<u16, Error> {
        self.read_array().map(|b| u16::from_be_bytes(*b))
    }

    /// Reads a big-endian `uint24`.
    ///
    /// # Errors
    ///
    /// [`Error::DecodeError`] when fewer than 3 bytes remain.
    pub fn read_u24(&mut self) -> Result<u32, Error> {
        self.read_array()
            .map(|&[a, b, c]| u32::from_be_bytes([0, a, b, c]))
    }

    /// Reads the content of a vector with a one-byte length prefix
    /// (`<0..2^8-1>`).
    ///
    /// # Errors
    ///
    /// [`Error::DecodeError`] when the prefix or the content runs past the
    /// end of the input.
    pub fn read_u8_prefixed(&mut self) -> Result<&'a [u8], Error> {
        self.read_prefixed(|r| r.read_u8().map(usize::from))
    }

    /// Reads the content of a vector with a two-byte length prefix
    /// (`<0..2^16-1>`).
    ///
    /// # Errors
    ///
    /// [`Error::DecodeError`] when the prefix or the content runs past the
    /// end of the input.
    pub fn read_u16_prefixed(&mut self) -> Result<&'a [u8], Error> {
        self.read_prefixed(|r| r.read_u16().map(usize::from))
    }

    /// Reads the content of a vector with a three-byte length prefix
    /// (`<0..2^24-1>`).
    ///
    /// # Errors
    ///
    /// [`Error::DecodeError`] when the prefix or the content runs past the
    /// end of the input.
    pub fn read_u24_prefixed(&mut self) -> Result<&'a [u8], Error> {
        self.read_prefixed(|r| usize::try_from(r.read_u24()?).map_err(|_| Error::DecodeError))
    }

    fn read_prefixed(
        &mut self,
        read_len: impl FnOnce(&mut Self) -> Result<usize, Error>,
    ) -> Result<&'a [u8], Error> {
        let mut r = self.clone();
        let len = read_len(&mut r)?;
        let content = r.read_bytes(len)?;
        *self = r;
        Ok(content)
    }
}
