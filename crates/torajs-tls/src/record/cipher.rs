//! Record protection under one traffic key (§5.2–§5.4).

use core::fmt;
use core::ops::Range;

use torajs_crypto::Aead;
use torajs_crypto::aead::{NONCE_LEN, TAG_LEN};
use torajs_crypto::chacha20poly1305::ChaCha20Poly1305;
use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::gcm::{Aes128Gcm, Aes256Gcm};

use super::header::check_fragment;
use super::{ContentType, HEADER_LEN, MAX_INNER_LEN, MAX_PLAINTEXT_LEN, RecordHeader};
use crate::error::Error;

/// Where the content of an opened record lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Opened {
    content_type: ContentType,
    content_len: usize,
}

impl Opened {
    /// The content type carried inside the protected record.
    #[must_use]
    pub const fn content_type(&self) -> ContentType {
        self.content_type
    }

    /// The range of the content within the buffer given to
    /// [`RecordCipher::open`]; it starts at [`HEADER_LEN`].
    #[must_use]
    pub const fn range(&self) -> Range<usize> {
        HEADER_LEN..HEADER_LEN + self.content_len
    }
}

enum Engine {
    Aes128Gcm(Aes128Gcm),
    Aes256Gcm(Aes256Gcm),
    ChaCha20Poly1305(ChaCha20Poly1305),
}

/// The protection of one direction of a connection under one traffic key:
/// the AEAD key, the IV and the record sequence number (§5.2, §5.3).
///
/// The sequence number starts at 0 and goes up by one with every record
/// sealed or opened successfully. Once a record's fragment is rejected,
/// whether it is shorter than a tag, fails authentication, or decrypts to
/// content RFC 8446 forbids, the cipher stays closed: the connection has to
/// end (§5.2, §5.4), so every later [`open`](RecordCipher::open) fails with
/// [`Error::BadRecordMac`] without decrypting.
///
/// The IV is wiped on drop, the AEAD key by its own type; `Debug` prints
/// the algorithm, the sequence number and whether the cipher is closed.
pub struct RecordCipher {
    engine: Engine,
    iv: [u8; NONCE_LEN],
    seq: u64,
    failed: bool,
}

impl fmt::Debug for RecordCipher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let aead = match self.engine {
            Engine::Aes128Gcm(_) => "AES-128-GCM",
            Engine::Aes256Gcm(_) => "AES-256-GCM",
            Engine::ChaCha20Poly1305(_) => "ChaCha20-Poly1305",
        };
        f.debug_struct("RecordCipher")
            .field("aead", &aead)
            .field("seq", &self.seq)
            .field("failed", &self.failed)
            .finish_non_exhaustive()
    }
}

impl Drop for RecordCipher {
    fn drop(&mut self) {
        zeroize(&mut self.iv);
    }
}

impl RecordCipher {
    /// AES-128-GCM, for `TLS_AES_128_GCM_SHA256`. `cpu` selects the
    /// hardware or the portable code.
    #[must_use]
    pub fn aes_128_gcm(key: &[u8; 16], iv: &[u8; NONCE_LEN], cpu: CpuFeatures) -> Self {
        RecordCipher::with(Engine::Aes128Gcm(Aes128Gcm::new(key, cpu)), iv)
    }

    /// AES-256-GCM, for `TLS_AES_256_GCM_SHA384`.
    #[must_use]
    pub fn aes_256_gcm(key: &[u8; 32], iv: &[u8; NONCE_LEN], cpu: CpuFeatures) -> Self {
        RecordCipher::with(Engine::Aes256Gcm(Aes256Gcm::new(key, cpu)), iv)
    }

    /// ChaCha20-Poly1305, for `TLS_CHACHA20_POLY1305_SHA256`.
    #[must_use]
    pub fn chacha20_poly1305(key: &[u8; 32], iv: &[u8; NONCE_LEN], cpu: CpuFeatures) -> Self {
        let engine = Engine::ChaCha20Poly1305(ChaCha20Poly1305::new(key, cpu));
        RecordCipher::with(engine, iv)
    }

    fn with(engine: Engine, iv: &[u8; NONCE_LEN]) -> Self {
        RecordCipher {
            engine,
            iv: *iv,
            seq: 0,
            failed: false,
        }
    }

    /// The sequence number the next record will use.
    #[must_use]
    pub const fn sequence_number(&self) -> u64 {
        self.seq
    }

    /// Moves the sequence number, for tests of what happens near its
    /// limits.
    #[cfg(test)]
    pub(crate) fn set_sequence_number(&mut self, seq: u64) {
        self.seq = seq;
    }

    /// The nonce of the next record: the IV XORed with the sequence
    /// number, big-endian and left-padded with zeros (§5.3).
    fn nonce(&self) -> Result<[u8; NONCE_LEN], Error> {
        // 2^64 - 1 is never used, so the counter cannot wrap
        if self.seq == u64::MAX {
            return Err(Error::SequenceExhausted);
        }
        let mut nonce = self.iv;
        for (n, s) in nonce[NONCE_LEN - 8..]
            .iter_mut()
            .zip(self.seq.to_be_bytes())
        {
            *n ^= s;
        }
        Ok(nonce)
    }

    /// Protects one record in place (`TLSCiphertext`, §5.2).
    ///
    /// On entry `record[HEADER_LEN..HEADER_LEN + content_len]` holds the
    /// content. `seal` appends the content type and `padding_len` zero
    /// bytes (`TLSInnerPlaintext`, §5.4), encrypts them in place, appends
    /// the tag and writes the header in front, with the outer type
    /// `application_data`. Returns the length of the record, which starts
    /// at `record[0]`.
    ///
    /// The content-type rules are the same as those [`open`](Self::open)
    /// enforces on the peer's records.
    ///
    /// # Errors
    ///
    /// [`Error::UnexpectedContentType`] for `change_cipher_spec`, which is
    /// never protected (§5); [`Error::EmptyFragment`] for empty content of
    /// any type but application data (§5.1);
    /// [`Error::MessageTooLong`] when the content and the padding together
    /// exceed [`MAX_PLAINTEXT_LEN`]; [`Error::BufferTooSmall`] when the
    /// record does not fit in `record`; [`Error::SequenceExhausted`] when
    /// the key has protected 2^64 - 1 records.
    pub fn seal(
        &mut self,
        content_type: ContentType,
        record: &mut [u8],
        content_len: usize,
        padding_len: usize,
    ) -> Result<usize, Error> {
        if content_type == ContentType::ChangeCipherSpec {
            return Err(Error::UnexpectedContentType);
        }
        check_fragment(content_type, content_len)?;
        let inner_len = content_len
            .checked_add(padding_len)
            .filter(|&n| n <= MAX_PLAINTEXT_LEN)
            .ok_or(Error::MessageTooLong)?
            + 1;
        let record_len = HEADER_LEN + inner_len + TAG_LEN;
        let record = record.get_mut(..record_len).ok_or(Error::BufferTooSmall)?;
        let header = RecordHeader::new(ContentType::ApplicationData, inner_len + TAG_LEN)?;
        let mut nonce = self.nonce()?;

        let (head, fragment) = record.split_at_mut(HEADER_LEN);
        head.copy_from_slice(&header.encode());
        let (inner, tag_out) = fragment.split_at_mut(inner_len);
        inner[content_len] = content_type.into();
        inner[content_len + 1..].fill(0);
        let tag = match &self.engine {
            Engine::Aes128Gcm(k) => k.seal(&nonce, head, inner),
            Engine::Aes256Gcm(k) => k.seal(&nonce, head, inner),
            Engine::ChaCha20Poly1305(k) => k.seal(&nonce, head, inner),
        };
        zeroize(&mut nonce);
        // a record is far below every AEAD length limit
        tag_out.copy_from_slice(&tag.map_err(|_| Error::MessageTooLong)?);
        self.seq += 1;
        Ok(record_len)
    }

    /// Authenticates and decrypts one protected record in place
    /// (§5.2, §5.4), and strips its padding.
    ///
    /// `record` starts with a whole record, header included, as
    /// [`RecordHeader::parse`] frames it; bytes after it are not touched.
    /// The content ends up at [`Opened::range`].
    ///
    /// # Errors
    ///
    /// - [`Error::UnexpectedContentType`]: the outer type is not
    ///   `application_data`, or the inner type is not `alert`,
    ///   `handshake` or `application_data`.
    /// - [`Error::RecordOverflow`]: the fragment exceeds
    ///   [`MAX_CIPHERTEXT_LEN`](super::MAX_CIPHERTEXT_LEN), or the decrypted `TLSInnerPlaintext`
    ///   would exceed 2^14 + 1 bytes.
    /// - [`Error::DecodeError`]: `record` is shorter than its header says.
    /// - [`Error::BadRecordMac`]: the fragment is shorter than a tag, or
    ///   authentication fails.
    /// - [`Error::MissingContentType`]: the decrypted bytes are all zero.
    /// - [`Error::EmptyFragment`]: an empty handshake or alert content.
    /// - [`Error::SequenceExhausted`]: the key has opened 2^64 - 1 records.
    ///
    /// A fragment shorter than a tag, a failed authentication, and the
    /// three errors on the decrypted content (`UnexpectedContentType` for
    /// the inner type, `MissingContentType`, `EmptyFragment`) close the
    /// cipher: every later call returns [`Error::BadRecordMac`] without
    /// touching `record`. After a failed authentication and after the
    /// three errors on the decrypted content, the bytes between the
    /// header and the tag are overwritten with zeros, so no plaintext of a
    /// refused record reaches the caller.
    pub fn open(&mut self, record: &mut [u8]) -> Result<Opened, Error> {
        match self.try_open(record) {
            Ok(Some(opened)) => Ok(opened),
            Ok(None) => {
                self.failed = true;
                Err(Error::BadRecordMac)
            }
            Err(error) => Err(error),
        }
    }

    /// [`open`](Self::open), except that a record that fails
    /// authentication, or whose fragment is shorter than a tag, gives
    /// `None` and leaves the cipher as it was: open, at the same sequence
    /// number; the bytes between its header and its tag are then zeros,
    /// unless the fragment was shorter than a tag. A server skipping 0-RTT records it cannot read opens with
    /// this (§4.2.10).
    pub(crate) fn try_open(&mut self, record: &mut [u8]) -> Result<Option<Opened>, Error> {
        if self.failed {
            return Err(Error::BadRecordMac);
        }
        let head = *record
            .first_chunk::<HEADER_LEN>()
            .ok_or(Error::DecodeError)?;
        let header = RecordHeader::parse(&head)?;
        if header.content_type() != ContentType::ApplicationData {
            return Err(Error::UnexpectedContentType);
        }
        let fragment = record
            .get_mut(HEADER_LEN..header.record_len())
            .ok_or(Error::DecodeError)?;
        if fragment.len() > MAX_INNER_LEN + TAG_LEN {
            return Err(Error::RecordOverflow);
        }
        let mut nonce = self.nonce()?;
        let inner = self.authenticate(&nonce, &head, fragment);
        zeroize(&mut nonce);
        let Some(inner) = inner else {
            return Ok(None);
        };
        let parsed = parse_inner(inner);
        match parsed {
            Ok(_) => self.seq += 1,
            // a refused record hands no plaintext to the caller and takes
            // no sequence number, as when authentication fails
            Err(_) => {
                zeroize(inner);
                self.failed = true;
            }
        }
        parsed.map(Some)
    }

    /// Authenticates and decrypts a fragment that fits the length limits
    /// in place; the decrypted `TLSInnerPlaintext`, or `None` when the
    /// fragment is shorter than a tag or fails authentication.
    fn authenticate<'r>(
        &self,
        nonce: &[u8; NONCE_LEN],
        head: &[u8; HEADER_LEN],
        fragment: &'r mut [u8],
    ) -> Option<&'r mut [u8]> {
        let (inner, tag) = fragment.split_last_chunk_mut::<TAG_LEN>()?;
        let opened = match &self.engine {
            Engine::Aes128Gcm(k) => k.open(nonce, head, inner, tag),
            Engine::Aes256Gcm(k) => k.open(nonce, head, inner, tag),
            Engine::ChaCha20Poly1305(k) => k.open(nonce, head, inner, tag),
        };
        opened.ok().map(|()| inner)
    }
}

/// Finds the content type and the content of a decrypted
/// `TLSInnerPlaintext` (§5.4), and checks both.
fn parse_inner(inner: &[u8]) -> Result<Opened, Error> {
    let content_len = inner
        .iter()
        .rposition(|&b| b != 0)
        .ok_or(Error::MissingContentType)?;
    let content_type = match ContentType::try_from(inner[content_len])? {
        t @ (ContentType::Alert | ContentType::Handshake | ContentType::ApplicationData) => t,
        _ => return Err(Error::UnexpectedContentType),
    };
    check_fragment(content_type, content_len)?;
    Ok(Opened {
        content_type,
        content_len,
    })
}

#[cfg(test)]
mod tests;
