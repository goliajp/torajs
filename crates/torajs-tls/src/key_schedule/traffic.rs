//! Traffic secrets and what is derived from them: record keys (§7.3), the
//! `Finished` key (§4.4.4) and, for application traffic secrets, the next
//! generation of the secret (§7.2).

use torajs_crypto::aead::NONCE_LEN;
use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::hmac::Hmac;

use super::{HashAlgorithm, Secret, Suite, debug_type_name, labels};
use crate::error::Error;
use crate::record::{AeadAlgorithm, RecordCipher};

/// One direction's handshake traffic secret (§7.1), which protects the
/// encrypted handshake messages and keys that direction's `Finished`.
///
/// It has no further generations: `KeyUpdate` (§4.6.3) is sent only after
/// the handshake, so unlike [`ApplicationTrafficSecret`] the type has no
/// `next`.
pub struct HandshakeTrafficSecret<H: HashAlgorithm>(Secret<H>);

/// One direction's application traffic secret (§7.1), or a later
/// generation of it (§7.2).
///
/// ```
/// use torajs_crypto::Digest;
/// use torajs_crypto::sha2::Sha256;
/// use torajs_tls::key_schedule::{EarlySecret, Suite};
///
/// let master = EarlySecret::<Sha256>::new()
///     .into_handshake_secret(&[7; 32])
///     .into_master_secret();
/// let finished_hash = Sha256::digest(b"ClientHello...server Finished");
/// let secret = master.client_application_traffic_secret(&finished_hash);
/// let key = secret.traffic_key(Suite::AES_128_GCM_SHA256);
///
/// // after a KeyUpdate, the next generation and its key
/// let secret = secret.next();
/// let next_key = secret.traffic_key(Suite::AES_128_GCM_SHA256);
/// assert_ne!(key.key(), next_key.key());
/// ```
pub struct ApplicationTrafficSecret<H: HashAlgorithm>(Secret<H>);

/// The key that makes and checks `Finished.verify_data` (§4.4.4).
pub struct FinishedKey<H: HashAlgorithm>(Secret<H>);

debug_type_name!(
    HandshakeTrafficSecret,
    ApplicationTrafficSecret,
    FinishedKey
);

/// The methods both kinds of traffic secret have.
macro_rules! traffic_secret_methods {
    ($ty:ident) => {
        impl<H: HashAlgorithm> $ty<H> {
            pub(super) fn from_secret(secret: Secret<H>) -> Self {
                $ty(secret)
            }

            /// The secret's bytes.
            #[must_use]
            pub fn as_bytes(&self) -> &[u8] {
                self.0.as_bytes()
            }

            /// The record key and IV for `suite` (§7.3):
            /// `HKDF-Expand-Label(., "key", "", key_length)` and
            /// `HKDF-Expand-Label(., "iv", "", iv_length)`.
            #[must_use]
            pub fn traffic_key(&self, suite: Suite<H>) -> TrafficKey {
                traffic_key(&self.0, suite)
            }

            /// `finished_key`: `HKDF-Expand-Label(., "finished", "", Hash.length)`
            /// (§4.4.4).
            #[must_use]
            pub fn finished_key(&self) -> FinishedKey<H> {
                FinishedKey(self.0.expand_label_secret(&labels::FINISHED, None))
            }
        }
    };
}

traffic_secret_methods!(HandshakeTrafficSecret);
traffic_secret_methods!(ApplicationTrafficSecret);

impl<H: HashAlgorithm> ApplicationTrafficSecret<H> {
    /// The next generation of the secret, used after a `KeyUpdate`
    /// (§7.2): `HKDF-Expand-Label(., "traffic upd", "", Hash.length)`.
    ///
    /// The current generation is consumed and wiped, as §7.2 asks once
    /// its keys are no longer needed; derive its [`TrafficKey`] first.
    #[must_use]
    pub fn next(self) -> Self {
        ApplicationTrafficSecret(self.0.expand_label_secret(&labels::TRAFFIC_UPD, None))
    }

    /// [`next`](Self::next) in place, for a secret kept in a field; the
    /// current generation is wiped when it is replaced.
    pub(crate) fn advance(&mut self) {
        self.0 = self.0.expand_label_secret(&labels::TRAFFIC_UPD, None);
    }
}

/// The record key and IV of `secret` for `suite` (§7.3).
fn traffic_key<H: HashAlgorithm>(secret: &Secret<H>, suite: Suite<H>) -> TrafficKey {
    let mut tk = TrafficKey {
        key: match suite.aead() {
            AeadAlgorithm::Aes128Gcm => KeyBytes::Aes128Gcm([0; 16]),
            AeadAlgorithm::Aes256Gcm => KeyBytes::Aes256Gcm([0; 32]),
            AeadAlgorithm::ChaCha20Poly1305 => KeyBytes::ChaCha20Poly1305([0; 32]),
        },
        iv: [0; NONCE_LEN],
    };
    match &mut tk.key {
        KeyBytes::Aes128Gcm(k) => secret.expand_label(&labels::KEY, k),
        KeyBytes::Aes256Gcm(k) | KeyBytes::ChaCha20Poly1305(k) => {
            secret.expand_label(&labels::KEY, k);
        }
    }
    secret.expand_label(&labels::IV, &mut tk.iv);
    tk
}

impl<H: HashAlgorithm> FinishedKey<H> {
    /// The key's bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }

    /// `verify_data = HMAC(finished_key, transcript_hash)` for a
    /// `Finished` message to send.
    #[must_use]
    pub fn verify_data(&self, transcript_hash: &H::Output) -> H::Output {
        Hmac::<H>::mac(self.as_bytes(), transcript_hash.as_ref())
    }

    /// Checks the `verify_data` of a received `Finished` message, in time
    /// that does not depend on where it differs.
    ///
    /// # Errors
    ///
    /// [`Error::DecodeError`] when `verify_data` is not `Hash.length`
    /// bytes long, a message of the wrong length (§6);
    /// [`Error::BadFinished`] when it is not the expected value.
    pub fn verify(&self, transcript_hash: &H::Output, verify_data: &[u8]) -> Result<(), Error> {
        if verify_data.len() != transcript_hash.as_ref().len() {
            return Err(Error::DecodeError);
        }
        Hmac::<H>::new(self.as_bytes())
            .chain(transcript_hash.as_ref())
            .verify(verify_data)
            .map_err(|_| Error::BadFinished)
    }
}

enum KeyBytes {
    Aes128Gcm([u8; 16]),
    Aes256Gcm([u8; 32]),
    ChaCha20Poly1305([u8; 32]),
}

impl KeyBytes {
    fn as_mut(&mut self) -> &mut [u8] {
        match self {
            KeyBytes::Aes128Gcm(k) => k,
            KeyBytes::Aes256Gcm(k) | KeyBytes::ChaCha20Poly1305(k) => k,
        }
    }
}

/// The AEAD key and IV of one traffic secret (§7.3). Wiped on drop;
/// `Debug` prints only the algorithm.
pub struct TrafficKey {
    key: KeyBytes,
    iv: [u8; NONCE_LEN],
}

impl core::fmt::Debug for TrafficKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("TrafficKey")
            .field("aead", &self.algorithm())
            .finish_non_exhaustive()
    }
}

impl Drop for TrafficKey {
    fn drop(&mut self) {
        zeroize(self.key.as_mut());
        zeroize(&mut self.iv);
    }
}

impl TrafficKey {
    /// The AEAD the key is for.
    #[must_use]
    pub const fn algorithm(&self) -> AeadAlgorithm {
        match self.key {
            KeyBytes::Aes128Gcm(_) => AeadAlgorithm::Aes128Gcm,
            KeyBytes::Aes256Gcm(_) => AeadAlgorithm::Aes256Gcm,
            KeyBytes::ChaCha20Poly1305(_) => AeadAlgorithm::ChaCha20Poly1305,
        }
    }

    /// The key bytes, [`AeadAlgorithm::key_len`] of them.
    #[must_use]
    pub fn key(&self) -> &[u8] {
        match &self.key {
            KeyBytes::Aes128Gcm(k) => k,
            KeyBytes::Aes256Gcm(k) | KeyBytes::ChaCha20Poly1305(k) => k,
        }
    }

    /// The IV.
    #[must_use]
    pub const fn iv(&self) -> &[u8; NONCE_LEN] {
        &self.iv
    }

    /// A record cipher under this key, starting at sequence number 0.
    /// `cpu` selects the hardware or the portable code.
    #[must_use]
    pub fn record_cipher(&self, cpu: CpuFeatures) -> RecordCipher {
        match &self.key {
            KeyBytes::Aes128Gcm(k) => RecordCipher::aes_128_gcm(k, &self.iv, cpu),
            KeyBytes::Aes256Gcm(k) => RecordCipher::aes_256_gcm(k, &self.iv, cpu),
            KeyBytes::ChaCha20Poly1305(k) => RecordCipher::chacha20_poly1305(k, &self.iv, cpu),
        }
    }
}
