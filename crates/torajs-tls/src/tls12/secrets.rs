//! The secrets of a TLS 1.2 connection: the extended master secret
//! (RFC 7627 §4), the key block (RFC 5246 §6.3) and the `verify_data` of
//! the `Finished` messages (RFC 5246 §7.4.9).

use core::fmt;

use torajs_crypto::ct::ct_eq;
use torajs_crypto::ct::zeroize::zeroize;

use super::prf::prf;
use crate::client::RANDOM_LEN;
use crate::error::Error;
use crate::key_schedule::HashAlgorithm;
use crate::record::AeadAlgorithm;

/// Length of the master secret (RFC 5246 §8.1).
const MASTER_LEN: usize = 48;

/// Length of `verify_data` for every cipher suite this crate implements
/// (RFC 5246 §7.4.9).
pub(crate) const VERIFY_DATA_LEN: usize = 12;

/// The longest key block: ChaCha20-Poly1305's two 32-byte keys and two
/// 12-byte IVs (RFC 7905 §2).
const MAX_KEY_BLOCK_LEN: usize = 2 * 32 + 2 * 12;

/// The extended master secret of one connection, under the hash `H` of
/// its cipher suite. Wiped on drop; `Debug` prints only the type.
pub(crate) struct MasterSecret {
    bytes: [u8; MASTER_LEN],
}

impl fmt::Debug for MasterSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MasterSecret").finish_non_exhaustive()
    }
}

impl Drop for MasterSecret {
    fn drop(&mut self) {
        zeroize(&mut self.bytes);
    }
}

impl MasterSecret {
    /// `PRF(premaster, "extended master secret", session_hash)[0..48]`
    /// (RFC 7627 §4), where `session_hash` is the transcript hash from the
    /// `ClientHello` up to and including the `ClientKeyExchange`. The
    /// master secret of RFC 5246 §8.1, without the session hash, is never
    /// derived.
    pub(crate) fn extended<H: HashAlgorithm>(premaster: &[u8], session_hash: &[u8]) -> Self {
        let mut bytes = [0; MASTER_LEN];
        prf::<H>(
            premaster,
            b"extended master secret",
            &[session_hash],
            &mut bytes,
        );
        MasterSecret { bytes }
    }

    /// The key block for `aead` (RFC 5246 §6.3): `PRF(master, "key
    /// expansion", server_random || client_random)`, cut into the two
    /// write keys and the two write IVs; AEAD suites take no MAC keys.
    pub(crate) fn key_block<H: HashAlgorithm>(
        &self,
        aead: AeadAlgorithm,
        server_random: &[u8; RANDOM_LEN],
        client_random: &[u8; RANDOM_LEN],
    ) -> KeyBlock {
        let key_len = aead.key_len();
        let iv_len = implicit_iv_len(aead);
        let mut block = KeyBlock {
            bytes: [0; MAX_KEY_BLOCK_LEN],
            key_len,
            iv_len,
        };
        let len = key_len.saturating_add(iv_len).saturating_mul(2);
        if let Some(out) = block.bytes.get_mut(..len) {
            prf::<H>(
                &self.bytes,
                b"key expansion",
                &[server_random, client_random],
                out,
            );
        }
        block
    }

    /// The `verify_data` of the client's `Finished` when `client`, else of
    /// the server's: `PRF(master, "client finished" or "server finished",
    /// handshake_hash)[0..12]`, where `handshake_hash` is the transcript
    /// hash of every handshake message before that `Finished`.
    pub(crate) fn verify_data<H: HashAlgorithm>(
        &self,
        client: bool,
        handshake_hash: &[u8],
    ) -> [u8; VERIFY_DATA_LEN] {
        let label: &[u8] = if client {
            b"client finished"
        } else {
            b"server finished"
        };
        let mut out = [0; VERIFY_DATA_LEN];
        prf::<H>(&self.bytes, label, &[handshake_hash], &mut out);
        out
    }
}

/// The length of the IV the key block gives each side: the 4-byte salt of
/// AES-GCM (RFC 5288 §3), the whole 12-byte nonce mask of
/// ChaCha20-Poly1305 (RFC 7905 §2).
pub(crate) const fn implicit_iv_len(aead: AeadAlgorithm) -> usize {
    match aead {
        AeadAlgorithm::Aes128Gcm | AeadAlgorithm::Aes256Gcm => 4,
        AeadAlgorithm::ChaCha20Poly1305 => 12,
    }
}

/// The write keys and IVs of both sides, in the order RFC 5246 §6.3 cuts
/// them: client key, server key, client IV, server IV. Wiped on drop;
/// `Debug` prints only the lengths.
pub(crate) struct KeyBlock {
    bytes: [u8; MAX_KEY_BLOCK_LEN],
    key_len: usize,
    iv_len: usize,
}

impl fmt::Debug for KeyBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyBlock")
            .field("key_len", &self.key_len)
            .field("iv_len", &self.iv_len)
            .finish_non_exhaustive()
    }
}

impl Drop for KeyBlock {
    fn drop(&mut self) {
        zeroize(&mut self.bytes);
    }
}

impl KeyBlock {
    fn part(&self, index: usize) -> &[u8] {
        let (key, iv) = (self.key_len, self.iv_len);
        let (start, len) = match index {
            0 => (0, key),
            1 => (key, key),
            2 => (key.saturating_mul(2), iv),
            _ => (key.saturating_mul(2).saturating_add(iv), iv),
        };
        self.bytes
            .get(start..start.saturating_add(len))
            .unwrap_or(&[])
    }

    /// `client_write_key`.
    pub(crate) fn client_key(&self) -> &[u8] {
        self.part(0)
    }

    /// `server_write_key`.
    pub(crate) fn server_key(&self) -> &[u8] {
        self.part(1)
    }

    /// `client_write_IV`.
    pub(crate) fn client_iv(&self) -> &[u8] {
        self.part(2)
    }

    /// `server_write_IV`.
    pub(crate) fn server_iv(&self) -> &[u8] {
        self.part(3)
    }
}

/// Checks the body of the server's `Finished` against `expected`: a
/// `decode_error` when it is not 12 bytes long, a `decrypt_error`
/// ([`Error::BadFinished`]) when it differs, compared in constant time.
pub(crate) fn check_finished(expected: &[u8; VERIFY_DATA_LEN], body: &[u8]) -> Result<(), Error> {
    if body.len() != VERIFY_DATA_LEN {
        return Err(Error::DecodeError);
    }
    if ct_eq(expected, body).reveal() {
        Ok(())
    } else {
        Err(Error::BadFinished)
    }
}

#[cfg(test)]
mod tests;
