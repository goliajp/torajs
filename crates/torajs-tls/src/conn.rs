//! What the client and the server connection share: the two buffers
//! they borrow, the dummy `change_cipher_spec` record, the closing state
//! of the sending side, and when a record key is worn out.

mod buffers;

pub(crate) use buffers::{RecvBuf, SendBuf};

use crate::record::{AeadAlgorithm, RecordCipher};

/// The endpoint's own `close_notify` (§6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Closing {
    Open,
    /// Asked for, not written yet.
    Due,
    Sent,
}

/// The unprotected `change_cipher_spec` record: type 20, version 0x0303,
/// length 1, the byte 1.
pub(crate) const CCS_RECORD: [u8; 6] = [20, 3, 3, 0, 1, 1];

/// Whether a key that has protected `seq` records must be replaced before
/// the next one: §5.5 allows 2^24.5 full-size records under one AES-GCM
/// key, taken here as 2^24; ChaCha20-Poly1305 is limited only by the
/// sequence number, of which 2^64 - 1 is never used (§5.3). The last
/// record under a key is the `KeyUpdate` that replaces it.
pub(crate) fn key_worn_out(cipher: &RecordCipher, aead: AeadAlgorithm) -> bool {
    let limit = match aead {
        AeadAlgorithm::Aes128Gcm | AeadAlgorithm::Aes256Gcm => 1 << 24,
        AeadAlgorithm::ChaCha20Poly1305 => u64::MAX,
    };
    cipher.sequence_number() >= limit - 1
}
