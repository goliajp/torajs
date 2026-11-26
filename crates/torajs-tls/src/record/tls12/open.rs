//! Opening a received TLS 1.2 record.

use torajs_crypto::aead::TAG_LEN;
use torajs_crypto::ct::zeroize::zeroize;

use super::{EXPLICIT_LEN, Opened12, Tls12Cipher};
use crate::conn::Protect;
use crate::error::Error;
use crate::record::header::check_fragment;
use crate::record::{ContentType, HEADER_LEN, MAX_PLAINTEXT_LEN, RecordHeader};

impl Tls12Cipher {
    /// Authenticates and decrypts the whole record at the start of
    /// `record` in place.
    ///
    /// # Errors
    ///
    /// - [`Error::UnexpectedContentType`]: the header's type is not
    ///   `alert`, `handshake` or `application_data`.
    /// - [`Error::DecodeError`]: `record` is shorter than its header says.
    /// - [`Error::BadRecordMac`]: the fragment is shorter than the
    ///   explicit nonce part and the tag, or fails authentication.
    /// - [`Error::RecordOverflow`]: the content would exceed
    ///   [`MAX_PLAINTEXT_LEN`].
    /// - [`Error::EmptyFragment`]: an empty handshake or alert content.
    /// - [`Error::SequenceExhausted`]: the key has opened 2^64 - 1 records.
    ///
    /// Every error but `DecodeError` and `SequenceExhausted` closes the
    /// cipher; after a failed authentication the ciphertext is zeros.
    pub(crate) fn open(&mut self, record: &mut [u8]) -> Result<Opened12, Error> {
        if self.failed {
            return Err(Error::BadRecordMac);
        }
        let result = self.try_open(record);
        if matches!(
            result,
            Err(Error::UnexpectedContentType
                | Error::BadRecordMac
                | Error::RecordOverflow
                | Error::EmptyFragment)
        ) {
            self.failed = true;
        }
        result
    }

    fn try_open(&mut self, record: &mut [u8]) -> Result<Opened12, Error> {
        let head = *record
            .first_chunk::<HEADER_LEN>()
            .ok_or(Error::DecodeError)?;
        let header = RecordHeader::parse(&head)?;
        let content_type = header.content_type();
        if content_type == ContentType::ChangeCipherSpec {
            return Err(Error::UnexpectedContentType);
        }
        let fragment = record
            .get_mut(HEADER_LEN..header.record_len())
            .ok_or(Error::DecodeError)?;
        let (explicit, rest) = fragment
            .split_at_mut_checked(self.explicit_len())
            .ok_or(Error::BadRecordMac)?;
        let (content, tag) = rest
            .split_last_chunk_mut::<TAG_LEN>()
            .ok_or(Error::BadRecordMac)?;
        if content.len() > MAX_PLAINTEXT_LEN {
            return Err(Error::RecordOverflow);
        }
        let mut explicit_part = [0; EXPLICIT_LEN];
        if self.explicit {
            explicit_part.copy_from_slice(explicit);
        }
        let mut nonce = self.nonce(&explicit_part)?;
        let aad = self.aad(content_type, content.len())?;
        let opened = self.engine.open(&nonce, &aad, content, tag);
        zeroize(&mut nonce);
        opened.map_err(|_| Error::BadRecordMac)?;
        check_fragment(content_type, content.len())?;
        self.seq = self.seq.saturating_add(1);
        let start = self.content_offset();
        Ok(Opened12 {
            content_type,
            range: start..start.saturating_add(content.len()),
        })
    }
}
