//! The key schedule (RFC 8446 §7.1–§7.3, §4.4.4).
//!
//! Each stage of the schedule is a type of its own, and moving to the next
//! stage consumes the previous one, so a secret is wiped as soon as the
//! schedule no longer needs it:
//!
//! ```text
//! EarlySecret ──(ECDHE)──▶ HandshakeSecret ──▶ MasterSecret
//!                              │                   │
//!                              ▼                   ▼
//!               client / server handshake   client / server application
//!                       TrafficSecret         TrafficSecret, exporter and
//!                                             resumption master secrets
//! TrafficSecret ──▶ TrafficKey (key + IV) ──▶ RecordCipher
//!               ──▶ FinishedKey (verify_data)
//!               ──▶ next TrafficSecret (KeyUpdate)
//! ```
//!
//! The hash is a type parameter: [`Sha256`] for `TLS_AES_128_GCM_SHA256`
//! and `TLS_CHACHA20_POLY1305_SHA256`, [`Sha384`] for
//! `TLS_AES_256_GCM_SHA384`. Transcript hashes are passed in as computed
//! by the caller over the handshake messages (§4.4.1).
//!
//! Every secret is wiped when dropped, and `Debug` prints only the type.
//!
//! ```
//! use torajs_crypto::Digest;
//! use torajs_crypto::cpu::CpuFeatures;
//! use torajs_crypto::sha2::Sha256;
//! use torajs_tls::key_schedule::EarlySecret;
//! use torajs_tls::record::AeadAlgorithm;
//!
//! let shared_secret = [7u8; 32]; // from the key exchange
//! let hello_hash = Sha256::digest(b"ClientHello...ServerHello");
//! let hs = EarlySecret::<Sha256>::new().into_handshake_secret(&shared_secret);
//! let server_hs = hs.server_handshake_traffic_secret(&hello_hash);
//! let mut rx = server_hs
//!     .traffic_key(AeadAlgorithm::Aes128Gcm)
//!     .record_cipher(CpuFeatures::compile_time());
//! # let _ = &mut rx;
//! let finished = server_hs.finished_key();
//! let verify_data = finished.verify_data(&hello_hash);
//! assert!(finished.verify(&hello_hash, &verify_data).is_ok());
//! ```

mod secret;
mod traffic;

use torajs_crypto::Digest;
use torajs_crypto::sha2::{Sha256, Sha384};

pub use secret::Secret;
pub use traffic::{FinishedKey, TrafficKey, TrafficSecret};

/// A hash TLS 1.3 runs its key schedule with: [`Sha256`] or [`Sha384`].
///
/// The trait is sealed; it cannot be implemented outside this crate.
pub trait HashAlgorithm: Digest + sealed::Sealed {}

impl HashAlgorithm for Sha256 {}
impl HashAlgorithm for Sha384 {}

mod sealed {
    pub trait Sealed {}
    impl Sealed for torajs_crypto::sha2::Sha256 {}
    impl Sealed for torajs_crypto::sha2::Sha384 {}
}

/// Longest output of a [`HashAlgorithm`]: SHA-384's 48 bytes.
pub const MAX_HASH_LEN: usize = 48;

/// The early secret (§7.1): `HKDF-Extract(0, 0)`, the start of the
/// schedule when no pre-shared key is used.
pub struct EarlySecret<H: HashAlgorithm>(Secret<H>);

/// The handshake secret (§7.1), extracted from the (EC)DHE shared secret.
pub struct HandshakeSecret<H: HashAlgorithm>(Secret<H>);

/// The master secret (§7.1).
pub struct MasterSecret<H: HashAlgorithm>(Secret<H>);

impl<H: HashAlgorithm> EarlySecret<H> {
    /// `HKDF-Extract(salt = 0, IKM = 0)`: the early secret with no
    /// pre-shared key, where both are `Hash.length` zero bytes.
    #[must_use]
    pub fn new() -> Self {
        EarlySecret(Secret::extract(&[], &[0; MAX_HASH_LEN][..H::OUTPUT_LEN]))
    }

    /// The secret's bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }

    /// `HKDF-Extract(Derive-Secret(., "derived", ""), shared_secret)`: the
    /// handshake secret. The early secret is wiped.
    #[must_use]
    pub fn into_handshake_secret(self, shared_secret: &[u8]) -> HandshakeSecret<H> {
        HandshakeSecret(self.0.next_stage(shared_secret))
    }
}

impl<H: HashAlgorithm> Default for EarlySecret<H> {
    fn default() -> Self {
        EarlySecret::new()
    }
}

impl<H: HashAlgorithm> HandshakeSecret<H> {
    /// The secret's bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }

    /// `client_handshake_traffic_secret`:
    /// `Derive-Secret(., "c hs traffic", ClientHello...ServerHello)`.
    #[must_use]
    pub fn client_handshake_traffic_secret(&self, transcript_hash: &H::Output) -> TrafficSecret<H> {
        TrafficSecret::from_secret(self.0.derive(b"c hs traffic", transcript_hash.as_ref()))
    }

    /// `server_handshake_traffic_secret`:
    /// `Derive-Secret(., "s hs traffic", ClientHello...ServerHello)`.
    #[must_use]
    pub fn server_handshake_traffic_secret(&self, transcript_hash: &H::Output) -> TrafficSecret<H> {
        TrafficSecret::from_secret(self.0.derive(b"s hs traffic", transcript_hash.as_ref()))
    }

    /// `HKDF-Extract(Derive-Secret(., "derived", ""), 0)`: the master
    /// secret. The handshake secret is wiped.
    #[must_use]
    pub fn into_master_secret(self) -> MasterSecret<H> {
        MasterSecret(self.0.next_stage(&[0; MAX_HASH_LEN][..H::OUTPUT_LEN]))
    }
}

impl<H: HashAlgorithm> MasterSecret<H> {
    /// The secret's bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }

    /// `client_application_traffic_secret_0`:
    /// `Derive-Secret(., "c ap traffic", ClientHello...server Finished)`.
    #[must_use]
    pub fn client_application_traffic_secret(
        &self,
        transcript_hash: &H::Output,
    ) -> TrafficSecret<H> {
        TrafficSecret::from_secret(self.0.derive(b"c ap traffic", transcript_hash.as_ref()))
    }

    /// `server_application_traffic_secret_0`:
    /// `Derive-Secret(., "s ap traffic", ClientHello...server Finished)`.
    #[must_use]
    pub fn server_application_traffic_secret(
        &self,
        transcript_hash: &H::Output,
    ) -> TrafficSecret<H> {
        TrafficSecret::from_secret(self.0.derive(b"s ap traffic", transcript_hash.as_ref()))
    }

    /// `exporter_master_secret`:
    /// `Derive-Secret(., "exp master", ClientHello...server Finished)`.
    #[must_use]
    pub fn exporter_master_secret(&self, transcript_hash: &H::Output) -> Secret<H> {
        self.0.derive(b"exp master", transcript_hash.as_ref())
    }

    /// `resumption_master_secret`:
    /// `Derive-Secret(., "res master", ClientHello...client Finished)`.
    #[must_use]
    pub fn resumption_master_secret(&self, transcript_hash: &H::Output) -> Secret<H> {
        self.0.derive(b"res master", transcript_hash.as_ref())
    }
}

macro_rules! debug_type_name {
    ($($ty:ident),*) => {$(
        impl<H: HashAlgorithm> core::fmt::Debug for $ty<H> {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.debug_struct(stringify!($ty)).finish_non_exhaustive()
            }
        }
    )*};
}

debug_type_name!(EarlySecret, HandshakeSecret, MasterSecret);
pub(crate) use debug_type_name;

#[cfg(test)]
mod tests;
