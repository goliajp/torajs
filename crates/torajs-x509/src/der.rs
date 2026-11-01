//! A zero-copy reader for the Distinguished Encoding Rules (X.690 §10).
//!
//! [`Reader`] walks a byte slice one TLV (tag, length, value) at a time and
//! hands out sub-slices of the input. It accepts DER only: indefinite
//! lengths, lengths longer than needed, high tag numbers, non-minimal
//! integers and BER booleans are all rejected with [`Error::BadDer`].
//!
//! ```
//! use torajs_x509::der::{Reader, Tag};
//!
//! // SEQUENCE { INTEGER 5, BOOLEAN TRUE }
//! let input = [0x30, 0x06, 0x02, 0x01, 0x05, 0x01, 0x01, 0xff];
//! let (n, flag) = Reader::read_all(&input, |r| {
//!     r.read_sequence(|r| Ok((r.read_u64()?, r.read_bool()?)))
//! })?;
//! assert_eq!((n, flag), (5, true));
//! # Ok::<(), torajs_x509::Error>(())
//! ```

mod primitive;
mod tag;

pub use primitive::BitString;
pub use tag::Tag;

use crate::Error;

/// A cursor over DER input.
///
/// Every `read_*` method consumes one TLV on success. On error the reader
/// is left in an unspecified position and should be dropped.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    input: &'a [u8],
}

impl<'a> Reader<'a> {
    /// A reader positioned at the start of `input`.
    #[must_use]
    pub const fn new(input: &'a [u8]) -> Self {
        Reader { input }
    }

    /// Runs `f` on a reader over `input` and requires that it consumed all
    /// of it.
    ///
    /// # Errors
    ///
    /// Whatever `f` returns, or [`Error::TrailingData`] when bytes are left.
    pub fn read_all<R>(
        input: &'a [u8],
        f: impl FnOnce(&mut Reader<'a>) -> Result<R, Error>,
    ) -> Result<R, Error> {
        let mut reader = Reader::new(input);
        let r = f(&mut reader)?;
        reader.finish()?;
        Ok(r)
    }

    /// Checks that the reader is at the end of its input.
    ///
    /// # Errors
    ///
    /// [`Error::TrailingData`] when bytes are left.
    pub fn finish(self) -> Result<(), Error> {
        if self.input.is_empty() {
            Ok(())
        } else {
            Err(Error::TrailingData)
        }
    }

    /// Whether the whole input has been read.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.input.is_empty()
    }

    /// The input not yet read.
    #[must_use]
    pub const fn remaining(&self) -> &'a [u8] {
        self.input
    }

    /// Whether the next TLV has tag `tag`, without consuming anything.
    #[must_use]
    pub fn peek(&self, tag: Tag) -> bool {
        self.input.first() == Some(&tag.as_u8())
    }

    /// Reads one TLV of any tag and returns the tag, the value, and the
    /// whole encoding (identifier, length and value).
    ///
    /// # Errors
    ///
    /// [`Error::BadDer`] for a high tag number, an indefinite or
    /// non-minimal length, a length over four bytes, or a value that runs
    /// past the end of the input.
    pub fn read_tlv(&mut self) -> Result<(Tag, &'a [u8], &'a [u8]), Error> {
        let input = self.input;
        let (&id, rest) = input.split_first().ok_or(Error::BadDer)?;
        if id & tag::HIGH_TAG_NUMBER == tag::HIGH_TAG_NUMBER {
            return Err(Error::BadDer);
        }
        let (len, rest) = read_length(rest)?;
        if len > rest.len() {
            return Err(Error::BadDer);
        }
        let header = input.len() - rest.len();
        let (encoding, after) = input.split_at(header + len);
        self.input = after;
        Ok((Tag::from_u8(id), &encoding[header..], encoding))
    }

    /// Reads one TLV whose tag must be `tag` and returns its value.
    ///
    /// # Errors
    ///
    /// [`Error::BadDer`] for a different tag or a malformed TLV.
    pub fn read(&mut self, tag: Tag) -> Result<&'a [u8], Error> {
        Ok(self.read_encoded(tag)?.0)
    }

    /// Like [`Reader::read`], and also returns the whole encoding of the
    /// TLV, as needed for the signed part of a certificate.
    ///
    /// # Errors
    ///
    /// As for [`Reader::read`].
    pub fn read_encoded(&mut self, tag: Tag) -> Result<(&'a [u8], &'a [u8]), Error> {
        if !self.peek(tag) {
            return Err(Error::BadDer);
        }
        let (_, value, encoding) = self.read_tlv()?;
        Ok((value, encoding))
    }

    /// Reads the value of an optional field: `None` when the next TLV does
    /// not have tag `tag` (or the input is empty), without consuming it.
    ///
    /// # Errors
    ///
    /// As for [`Reader::read`] when the tag matches.
    pub fn read_optional(&mut self, tag: Tag) -> Result<Option<&'a [u8]>, Error> {
        if self.peek(tag) {
            self.read(tag).map(Some)
        } else {
            Ok(None)
        }
    }

    /// Reads a TLV with tag `tag` and runs `f` over its value, which `f`
    /// must consume completely.
    ///
    /// # Errors
    ///
    /// As for [`Reader::read`], whatever `f` returns, or
    /// [`Error::TrailingData`] when `f` leaves bytes of the value.
    pub fn read_nested<R>(
        &mut self,
        tag: Tag,
        f: impl FnOnce(&mut Reader<'a>) -> Result<R, Error>,
    ) -> Result<R, Error> {
        Reader::read_all(self.read(tag)?, f)
    }

    /// [`Reader::read_nested`] for a `SEQUENCE`.
    ///
    /// # Errors
    ///
    /// As for [`Reader::read_nested`].
    pub fn read_sequence<R>(
        &mut self,
        f: impl FnOnce(&mut Reader<'a>) -> Result<R, Error>,
    ) -> Result<R, Error> {
        self.read_nested(Tag::SEQUENCE, f)
    }

    /// [`Reader::read_nested`] for a `SET`. Element order is not checked;
    /// that is up to `f`.
    ///
    /// # Errors
    ///
    /// As for [`Reader::read_nested`].
    pub fn read_set<R>(
        &mut self,
        f: impl FnOnce(&mut Reader<'a>) -> Result<R, Error>,
    ) -> Result<R, Error> {
        self.read_nested(Tag::SET, f)
    }

    /// Reads an `EXPLICIT [n]` field: [`Reader::read_nested`] with
    /// [`Tag::context_constructed`]`(n)`, where `f` reads the single inner
    /// value. An `IMPLICIT [n]` field is read with [`Reader::read`] or
    /// [`Reader::read_nested`] and the matching context tag instead.
    ///
    /// # Errors
    ///
    /// As for [`Reader::read_nested`].
    ///
    /// # Panics
    ///
    /// When `n` is 31 or more, as for [`Tag::context_constructed`].
    pub fn read_explicit<R>(
        &mut self,
        n: u8,
        f: impl FnOnce(&mut Reader<'a>) -> Result<R, Error>,
    ) -> Result<R, Error> {
        self.read_nested(Tag::context_constructed(n), f)
    }

    /// [`Reader::read_explicit`] for an optional field: `None` when the
    /// next TLV is not `[n]`.
    ///
    /// # Errors
    ///
    /// As for [`Reader::read_nested`] when the tag matches.
    ///
    /// # Panics
    ///
    /// When `n` is 31 or more, as for [`Tag::context_constructed`].
    pub fn read_optional_explicit<R>(
        &mut self,
        n: u8,
        f: impl FnOnce(&mut Reader<'a>) -> Result<R, Error>,
    ) -> Result<Option<R>, Error> {
        if self.peek(Tag::context_constructed(n)) {
            self.read_explicit(n, f).map(Some)
        } else {
            Ok(None)
        }
    }
}

// X.690 §8.1.3 with the DER restrictions of §10.1: definite form only, and
// the long form only for lengths of 128 and up, with no leading zero octet
fn read_length(input: &[u8]) -> Result<(usize, &[u8]), Error> {
    let (&first, rest) = input.split_first().ok_or(Error::BadDer)?;
    if first < 0x80 {
        return Ok((usize::from(first), rest));
    }
    let count = usize::from(first & 0x7f);
    if !(1..=4).contains(&count) || rest.len() < count {
        return Err(Error::BadDer);
    }
    let (octets, rest) = rest.split_at(count);
    if octets[0] == 0 {
        return Err(Error::BadDer);
    }
    let len = octets
        .iter()
        .fold(0u32, |acc, &b| (acc << 8) | u32::from(b));
    if len < 0x80 {
        return Err(Error::BadDer);
    }
    let len = usize::try_from(len).map_err(|_| Error::BadDer)?;
    Ok((len, rest))
}
