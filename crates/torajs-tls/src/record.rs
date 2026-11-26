//! The record layer (RFC 8446 §5): record headers, the limits on record
//! lengths, and in-place protection of records under a traffic key.
//!
//! Records are read and written in buffers the caller owns. A buffer of
//! [`MIN_BUFFER_LEN`] bytes holds any record a conforming peer may send.
//!
//! ```
//! use torajs_crypto::cpu::CpuFeatures;
//! use torajs_tls::Error;
//! use torajs_tls::record::{ContentType, HEADER_LEN, RecordCipher, RecordHeader};
//!
//! let (key, iv) = ([0x11; 16], [0x22; 12]);
//! let cpu = CpuFeatures::compile_time();
//! let mut sender = RecordCipher::aes_128_gcm(&key, &iv, cpu);
//! let mut receiver = RecordCipher::aes_128_gcm(&key, &iv, cpu);
//!
//! // the content goes right after the room left for the header
//! let mut buf = [0u8; 64];
//! buf[HEADER_LEN..HEADER_LEN + 5].copy_from_slice(b"hello");
//! let len = sender.seal(ContentType::ApplicationData, &mut buf, 5, 0)?;
//!
//! let header = RecordHeader::parse(buf.first_chunk().ok_or(Error::DecodeError)?)?;
//! assert_eq!(header.record_len(), len);
//! let opened = receiver.open(&mut buf[..len])?;
//! assert_eq!(opened.content_type(), ContentType::ApplicationData);
//! assert_eq!(&buf[opened.range()], b"hello");
//! # Ok::<(), torajs_tls::Error>(())
//! ```

mod cipher;
mod engine;
mod header;
#[cfg(feature = "tls12")]
// nothing reaches TLS 1.2 until the client connection offers it
#[allow(dead_code)]
pub(crate) mod tls12;

pub use cipher::{Opened, RecordCipher};
pub use header::{ContentType, RecordHeader};

/// The AEAD that protects records, chosen by the cipher suite (§B.4).
///
/// ```
/// use torajs_tls::record::AeadAlgorithm;
///
/// assert_eq!(AeadAlgorithm::Aes256Gcm.key_len(), 32);
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AeadAlgorithm {
    /// AES-128-GCM, for `TLS_AES_128_GCM_SHA256`.
    Aes128Gcm,
    /// AES-256-GCM, for `TLS_AES_256_GCM_SHA384`.
    Aes256Gcm,
    /// ChaCha20-Poly1305, for `TLS_CHACHA20_POLY1305_SHA256`.
    ChaCha20Poly1305,
}

impl AeadAlgorithm {
    /// Length of the key in bytes.
    #[must_use]
    pub const fn key_len(self) -> usize {
        match self {
            AeadAlgorithm::Aes128Gcm => 16,
            AeadAlgorithm::Aes256Gcm | AeadAlgorithm::ChaCha20Poly1305 => 32,
        }
    }
}

/// Length of a record header: type, legacy version and length.
pub const HEADER_LEN: usize = 5;

/// Longest fragment of an unprotected record, and longest content of a
/// protected one: 2^14 bytes (§5.1).
pub const MAX_PLAINTEXT_LEN: usize = 1 << 14;

/// Longest fragment of a protected record: 2^14 + 256 bytes (§5.2).
pub const MAX_CIPHERTEXT_LEN: usize = MAX_PLAINTEXT_LEN + 256;

/// The size of a buffer that holds any record a conforming peer may send:
/// a header and the longest protected fragment.
pub const MIN_BUFFER_LEN: usize = HEADER_LEN + MAX_CIPHERTEXT_LEN;

/// Longest `TLSInnerPlaintext`: the content, its type byte and the
/// padding (§5.4).
const MAX_INNER_LEN: usize = MAX_PLAINTEXT_LEN + 1;

/// The legacy version every record but an initial `ClientHello` carries.
const TLS12: u16 = 0x0303;
