//! The AEAD behind record protection, and the nonce of a record under
//! one IV and sequence number (§5.3).

use torajs_crypto::Aead;
use torajs_crypto::aead::{AeadError, NONCE_LEN, TAG_LEN};
use torajs_crypto::chacha20poly1305::ChaCha20Poly1305;
use torajs_crypto::gcm::{Aes128Gcm, Aes256Gcm};

use crate::error::Error;

/// One AEAD key of the algorithms a cipher suite may name.
pub(super) enum Engine {
    Aes128Gcm(Aes128Gcm),
    Aes256Gcm(Aes256Gcm),
    ChaCha20Poly1305(ChaCha20Poly1305),
}

impl Engine {
    /// The algorithm's name, for `Debug`.
    pub(super) const fn name(&self) -> &'static str {
        match self {
            Engine::Aes128Gcm(_) => "AES-128-GCM",
            Engine::Aes256Gcm(_) => "AES-256-GCM",
            Engine::ChaCha20Poly1305(_) => "ChaCha20-Poly1305",
        }
    }

    pub(super) fn seal(
        &self,
        nonce: &[u8; NONCE_LEN],
        aad: &[u8],
        in_out: &mut [u8],
    ) -> Result<[u8; TAG_LEN], AeadError> {
        match self {
            Engine::Aes128Gcm(k) => k.seal(nonce, aad, in_out),
            Engine::Aes256Gcm(k) => k.seal(nonce, aad, in_out),
            Engine::ChaCha20Poly1305(k) => k.seal(nonce, aad, in_out),
        }
    }

    pub(super) fn open(
        &self,
        nonce: &[u8; NONCE_LEN],
        aad: &[u8],
        in_out: &mut [u8],
        tag: &[u8; TAG_LEN],
    ) -> Result<(), AeadError> {
        match self {
            Engine::Aes128Gcm(k) => k.open(nonce, aad, in_out, tag),
            Engine::Aes256Gcm(k) => k.open(nonce, aad, in_out, tag),
            Engine::ChaCha20Poly1305(k) => k.open(nonce, aad, in_out, tag),
        }
    }
}

/// The nonce of the record with sequence number `seq`: `iv` XORed with
/// the sequence number, big-endian and left-padded with zeros (§5.3).
pub(super) fn nonce(iv: &[u8; NONCE_LEN], seq: u64) -> Result<[u8; NONCE_LEN], Error> {
    // 2^64 - 1 is never used, so the counter cannot wrap
    if seq == u64::MAX {
        return Err(Error::SequenceExhausted);
    }
    let mut nonce = *iv;
    for (n, s) in nonce[NONCE_LEN - 8..].iter_mut().zip(seq.to_be_bytes()) {
        *n ^= s;
    }
    Ok(nonce)
}
