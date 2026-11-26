//! TLS 1.2 record protection with an AEAD (RFC 5246 §6.2.3.3): AES-GCM
//! (RFC 5288 §3) and ChaCha20-Poly1305 (RFC 7905 §2).

use core::fmt;
use core::ops::Range;

use torajs_crypto::aead::{NONCE_LEN, TAG_LEN};
use torajs_crypto::chacha20poly1305::ChaCha20Poly1305;
use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::gcm::{Aes128Gcm, Aes256Gcm};

use super::engine::{Engine, nonce};
use super::header::check_fragment;
use super::{AeadAlgorithm, ContentType, HEADER_LEN, MAX_PLAINTEXT_LEN, RecordHeader, TLS12};
use crate::conn::Protect;
use crate::error::Error;

/// Length of the explicit part of an AES-GCM nonce, carried in each
/// record in front of the ciphertext (RFC 5288 §3).
const EXPLICIT_LEN: usize = 8;

/// Length of the additional data: `seq_num`, type, version and length
/// (RFC 5246 §6.2.3.3).
const AAD_LEN: usize = 13;

/// The content of an opened TLS 1.2 record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Opened12 {
    pub(crate) content_type: ContentType,
    /// Where the content lies in the buffer given to
    /// [`Tls12Cipher::open`].
    pub(crate) range: Range<usize>,
}

/// The protection of one direction of a TLS 1.2 connection: the AEAD
/// key, the IV from the key block and the sequence number.
///
/// With AES-GCM the IV is the 4-byte salt and each record carries the
/// other 8 bytes of its nonce in front of the ciphertext: the sequence
/// number on the records this side seals, whatever the peer sent on the
/// records it opens. With ChaCha20-Poly1305 the nonce is the 12-byte IV
/// XORed with the sequence number, as in TLS 1.3. The record header
/// carries the real content type; there is no inner type and no padding.
///
/// Once a record fails, the cipher stays closed and every later
/// [`open`](Self::open) fails with [`Error::BadRecordMac`]. The IV is
/// wiped on drop; `Debug` prints the algorithm, the sequence number and
/// whether the cipher is closed.
pub(crate) struct Tls12Cipher {
    engine: Engine,
    iv: [u8; NONCE_LEN],
    explicit: bool,
    seq: u64,
    failed: bool,
}

impl fmt::Debug for Tls12Cipher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tls12Cipher")
            .field("aead", &self.engine.name())
            .field("seq", &self.seq)
            .field("failed", &self.failed)
            .finish_non_exhaustive()
    }
}

impl Drop for Tls12Cipher {
    fn drop(&mut self) {
        zeroize(&mut self.iv);
    }
}

impl Tls12Cipher {
    /// A cipher for `aead` from a write key and a write IV of the key
    /// block: a 4-byte IV for AES-GCM, a 12-byte one for
    /// ChaCha20-Poly1305.
    ///
    /// # Errors
    ///
    /// [`Error::BufferTooSmall`] when `key` or `iv` is not of the length
    /// `aead` takes.
    pub(crate) fn new(
        aead: AeadAlgorithm,
        key: &[u8],
        iv: &[u8],
        cpu: CpuFeatures,
    ) -> Result<Self, Error> {
        let mut full = [0; NONCE_LEN];
        let (engine, explicit) = match aead {
            AeadAlgorithm::Aes128Gcm => (Engine::Aes128Gcm(Aes128Gcm::new(array(key)?, cpu)), true),
            AeadAlgorithm::Aes256Gcm => (Engine::Aes256Gcm(Aes256Gcm::new(array(key)?, cpu)), true),
            AeadAlgorithm::ChaCha20Poly1305 => {
                let key = array(key)?;
                (
                    Engine::ChaCha20Poly1305(ChaCha20Poly1305::new(key, cpu)),
                    false,
                )
            }
        };
        let salt_len = if explicit {
            NONCE_LEN - EXPLICIT_LEN
        } else {
            NONCE_LEN
        };
        if iv.len() != salt_len {
            return Err(Error::BufferTooSmall);
        }
        full.get_mut(..salt_len)
            .ok_or(Error::BufferTooSmall)?
            .copy_from_slice(iv);
        Ok(Tls12Cipher {
            engine,
            iv: full,
            explicit,
            seq: 0,
            failed: false,
        })
    }

    /// Moves the sequence number, for tests of what happens near its
    /// limits.
    #[cfg(test)]
    pub(crate) fn set_sequence_number(&mut self, seq: u64) {
        self.seq = seq;
    }

    const fn explicit_len(&self) -> usize {
        if self.explicit { EXPLICIT_LEN } else { 0 }
    }

    /// The nonce of the record with sequence number `seq`, whose explicit
    /// part, with AES-GCM, is `explicit`.
    fn nonce(&self, explicit: &[u8; EXPLICIT_LEN]) -> Result<[u8; NONCE_LEN], Error> {
        if !self.explicit {
            return nonce(&self.iv, self.seq);
        }
        if self.seq == u64::MAX {
            return Err(Error::SequenceExhausted);
        }
        let mut nonce = self.iv;
        nonce[NONCE_LEN - EXPLICIT_LEN..].copy_from_slice(explicit);
        Ok(nonce)
    }

    /// `seq_num || type || version || length` (RFC 5246 §6.2.3.3), with
    /// the version a constant: a peer that wrote another one into its
    /// header fails authentication.
    fn aad(&self, content_type: ContentType, len: usize) -> Result<[u8; AAD_LEN], Error> {
        let len = u16::try_from(len).map_err(|_| Error::RecordOverflow)?;
        let mut aad = [0; AAD_LEN];
        aad[..8].copy_from_slice(&self.seq.to_be_bytes());
        aad[8] = content_type.into();
        aad[9..11].copy_from_slice(&TLS12.to_be_bytes());
        aad[11..].copy_from_slice(&len.to_be_bytes());
        Ok(aad)
    }

    /// Protects one record in place: on entry the content is at
    /// `record[content_offset()..][..content_len]`. Writes the header, the
    /// explicit nonce part with AES-GCM, the ciphertext and the tag;
    /// returns the length of the record.
    ///
    /// # Errors
    ///
    /// [`Error::UnexpectedContentType`] for `change_cipher_spec`, which
    /// goes out unprotected; [`Error::EmptyFragment`] for empty content of
    /// any type but application data; [`Error::MessageTooLong`] for
    /// content longer than [`MAX_PLAINTEXT_LEN`];
    /// [`Error::BufferTooSmall`] when the record does not fit in
    /// `record`; [`Error::SequenceExhausted`] when the key has protected
    /// 2^64 - 1 records.
    pub(crate) fn seal(
        &mut self,
        content_type: ContentType,
        record: &mut [u8],
        content_len: usize,
    ) -> Result<usize, Error> {
        if content_type == ContentType::ChangeCipherSpec {
            return Err(Error::UnexpectedContentType);
        }
        check_fragment(content_type, content_len)?;
        if content_len > MAX_PLAINTEXT_LEN {
            return Err(Error::MessageTooLong);
        }
        let fragment_len = content_len
            .checked_add(self.explicit_len())
            .and_then(|n| n.checked_add(TAG_LEN))
            .ok_or(Error::MessageTooLong)?;
        let header = RecordHeader::new(content_type, fragment_len)?;
        let record_len = header.record_len();
        let record = record.get_mut(..record_len).ok_or(Error::BufferTooSmall)?;
        let explicit = self.seq.to_be_bytes();
        let mut nonce = self.nonce(&explicit)?;
        let aad = self.aad(content_type, content_len)?;

        let (head, rest) = record
            .split_first_chunk_mut::<HEADER_LEN>()
            .ok_or(Error::BufferTooSmall)?;
        *head = header.encode();
        let (explicit_out, rest) = rest
            .split_at_mut_checked(self.explicit_len())
            .ok_or(Error::BufferTooSmall)?;
        for (out, byte) in explicit_out.iter_mut().zip(explicit) {
            *out = byte;
        }
        let (content, tag_out) = rest
            .split_at_mut_checked(content_len)
            .ok_or(Error::BufferTooSmall)?;
        let tag = self.engine.seal(&nonce, &aad, content);
        zeroize(&mut nonce);
        // a record is far below every AEAD length limit
        tag_out.copy_from_slice(&tag.map_err(|_| Error::MessageTooLong)?);
        // below u64::MAX, which nonce refuses
        self.seq = self.seq.saturating_add(1);
        Ok(record_len)
    }
}

impl Protect for Tls12Cipher {
    fn protect(
        &mut self,
        content_type: ContentType,
        record: &mut [u8],
        content_len: usize,
    ) -> Result<usize, Error> {
        self.seal(content_type, record, content_len)
    }

    fn content_offset(&self) -> usize {
        if self.explicit {
            HEADER_LEN + EXPLICIT_LEN
        } else {
            HEADER_LEN
        }
    }

    fn overhead(&self) -> usize {
        if self.explicit {
            HEADER_LEN + EXPLICIT_LEN + TAG_LEN
        } else {
            HEADER_LEN + TAG_LEN
        }
    }

    fn sequence_number(&self) -> u64 {
        self.seq
    }
}

fn array<const N: usize>(bytes: &[u8]) -> Result<&[u8; N], Error> {
    bytes.try_into().map_err(|_| Error::BufferTooSmall)
}

mod open;
#[cfg(test)]
mod tests;
