//! [`Writer`], the encoding half of the codec.

use core::fmt;

use crate::error::Error;

/// A cursor that appends encoded values to a buffer the caller owns.
///
/// Every write either appends the whole value, or fails and leaves the
/// written length where it was.
pub struct Writer<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl fmt::Debug for Writer<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Writer")
            .field("len", &self.len)
            .field("capacity", &self.buf.len())
            .finish()
    }
}

impl<'a> Writer<'a> {
    /// A writer that starts at the beginning of `buf`.
    pub fn new(buf: &'a mut [u8]) -> Self {
        Writer { buf, len: 0 }
    }

    /// Number of bytes written so far.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether nothing has been written yet.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The bytes written so far.
    #[must_use]
    pub fn written(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    /// Appends `bytes`.
    ///
    /// # Errors
    ///
    /// [`Error::BufferTooSmall`] when they do not fit in the buffer.
    pub fn put_bytes(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let end = self
            .len
            .checked_add(bytes.len())
            .filter(|&end| end <= self.buf.len())
            .ok_or(Error::BufferTooSmall)?;
        self.buf[self.len..end].copy_from_slice(bytes);
        self.len = end;
        Ok(())
    }

    /// Appends a `uint8`.
    ///
    /// # Errors
    ///
    /// [`Error::BufferTooSmall`] when the buffer is full.
    pub fn put_u8(&mut self, value: u8) -> Result<(), Error> {
        self.put_bytes(&[value])
    }

    /// Appends a big-endian `uint16`.
    ///
    /// # Errors
    ///
    /// [`Error::BufferTooSmall`] when it does not fit.
    pub fn put_u16(&mut self, value: u16) -> Result<(), Error> {
        self.put_bytes(&value.to_be_bytes())
    }

    /// Appends a big-endian `uint24`.
    ///
    /// # Errors
    ///
    /// [`Error::MessageTooLong`] when `value` exceeds 2^24 - 1;
    /// [`Error::BufferTooSmall`] when it does not fit.
    pub fn put_u24(&mut self, value: u32) -> Result<(), Error> {
        match value.to_be_bytes() {
            [0, rest @ ..] => self.put_bytes(&rest),
            _ => Err(Error::MessageTooLong),
        }
    }

    /// Appends a vector with a one-byte length prefix (`<0..2^8-1>`)
    /// whose content `body` writes; the prefix is filled in afterwards.
    ///
    /// # Errors
    ///
    /// The error of `body`; [`Error::MessageTooLong`] when the content
    /// exceeds 2^8 - 1 bytes; [`Error::BufferTooSmall`] when the prefix
    /// does not fit.
    pub fn put_u8_prefixed(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.put_prefixed::<1>(body)
    }

    /// Appends a vector with a two-byte length prefix (`<0..2^16-1>`).
    ///
    /// # Errors
    ///
    /// As [`Writer::put_u8_prefixed`], with a limit of 2^16 - 1 bytes.
    pub fn put_u16_prefixed(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.put_prefixed::<2>(body)
    }

    /// Appends a vector with a three-byte length prefix (`<0..2^24-1>`).
    ///
    /// # Errors
    ///
    /// As [`Writer::put_u8_prefixed`], with a limit of 2^24 - 1 bytes.
    pub fn put_u24_prefixed(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.put_prefixed::<3>(body)
    }

    fn put_prefixed<const W: usize>(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let start = self.len;
        let result = self
            .put_bytes(&[0; W])
            .and_then(|()| body(self))
            .and_then(|()| {
                let len = self.len - start - W;
                // u64 holds any W-byte prefix whatever the width of usize
                let prefix = u64::try_from(len)
                    .map_err(|_| Error::MessageTooLong)?
                    .to_be_bytes();
                let (high, low) = prefix.split_at(prefix.len() - W);
                if high.iter().any(|&b| b != 0) {
                    return Err(Error::MessageTooLong);
                }
                self.buf[start..start + W].copy_from_slice(low);
                Ok(())
            });
        if result.is_err() {
            self.len = start;
        }
        result
    }
}
