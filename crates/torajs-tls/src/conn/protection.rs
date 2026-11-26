//! How a connection protects the records of one direction: the TLS 1.3
//! [`RecordCipher`], or with the `tls12` feature the TLS 1.2 cipher,
//! behind one interface, [`Protect`], for the code that writes records.

use core::ops::Range;

use torajs_crypto::aead::TAG_LEN;

use crate::error::Error;
use crate::record::{ContentType, HEADER_LEN, RecordCipher};

/// Protection of the records one side sends.
pub(crate) trait Protect {
    /// Protects one record in place: its content is at
    /// `record[content_offset()..]`; returns the length of the record,
    /// which starts at `record[0]`.
    fn protect(
        &mut self,
        content_type: ContentType,
        record: &mut [u8],
        content_len: usize,
    ) -> Result<usize, Error>;

    /// Where the content of a record starts.
    fn content_offset(&self) -> usize;

    /// How much longer a protected record is than its content, its header
    /// included.
    fn overhead(&self) -> usize;

    /// The sequence number of the next record.
    fn sequence_number(&self) -> u64;
}

impl Protect for RecordCipher {
    fn protect(
        &mut self,
        content_type: ContentType,
        record: &mut [u8],
        content_len: usize,
    ) -> Result<usize, Error> {
        self.seal(content_type, record, content_len, 0)
    }

    fn content_offset(&self) -> usize {
        HEADER_LEN
    }

    // the content type byte and the tag; the client sends no padding
    fn overhead(&self) -> usize {
        HEADER_LEN + 1 + TAG_LEN
    }

    fn sequence_number(&self) -> u64 {
        RecordCipher::sequence_number(self)
    }
}

/// The record protection of one direction of a client connection.
#[derive(Debug)]
pub(crate) enum Protection {
    Tls13(RecordCipher),
    #[cfg(feature = "tls12")]
    Tls12(crate::record::tls12::Tls12Cipher),
}

impl Protection {
    /// Opens the whole record at the start of `record` in place: the
    /// content type and where the content lies in `record`.
    pub(crate) fn open(&mut self, record: &mut [u8]) -> Result<(ContentType, Range<usize>), Error> {
        match self {
            Protection::Tls13(cipher) => {
                let opened = cipher.open(record)?;
                Ok((opened.content_type(), opened.range()))
            }
            #[cfg(feature = "tls12")]
            Protection::Tls12(cipher) => {
                let opened = cipher.open(record)?;
                Ok((opened.content_type, opened.range))
            }
        }
    }

    /// Moves the sequence number, for tests of what happens near its
    /// limits.
    #[cfg(test)]
    pub(crate) fn set_sequence_number(&mut self, seq: u64) {
        match self {
            Protection::Tls13(cipher) => cipher.set_sequence_number(seq),
            #[cfg(feature = "tls12")]
            Protection::Tls12(cipher) => cipher.set_sequence_number(seq),
        }
    }
}

impl Protect for Protection {
    fn protect(
        &mut self,
        content_type: ContentType,
        record: &mut [u8],
        content_len: usize,
    ) -> Result<usize, Error> {
        match self {
            Protection::Tls13(cipher) => cipher.protect(content_type, record, content_len),
            #[cfg(feature = "tls12")]
            Protection::Tls12(cipher) => cipher.protect(content_type, record, content_len),
        }
    }

    fn content_offset(&self) -> usize {
        match self {
            Protection::Tls13(cipher) => cipher.content_offset(),
            #[cfg(feature = "tls12")]
            Protection::Tls12(cipher) => cipher.content_offset(),
        }
    }

    fn overhead(&self) -> usize {
        match self {
            Protection::Tls13(cipher) => cipher.overhead(),
            #[cfg(feature = "tls12")]
            Protection::Tls12(cipher) => cipher.overhead(),
        }
    }

    fn sequence_number(&self) -> u64 {
        match self {
            Protection::Tls13(cipher) => Protect::sequence_number(cipher),
            #[cfg(feature = "tls12")]
            Protection::Tls12(cipher) => Protect::sequence_number(cipher),
        }
    }
}
