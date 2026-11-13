//! The key schedule (RFC 8446 §7.1–§7.3, §4.4.4).
//!
//! Each stage of the schedule is a type of its own, and moving to the next
//! stage consumes the previous value, which is wiped when the next one has
//! been derived from it. A Rust move copies bytes, so copies of a secret
//! that the compiler made on the stack before it was consumed are not
//! wiped by this crate:
//!
//! ```text
//! EarlySecret ──(ECDHE)──▶ HandshakeSecret ──▶ MasterSecret
//!                              │                   │
//!                              ▼                   ▼
//!               client / server            client / server
//!               HandshakeTrafficSecret     ApplicationTrafficSecret,
//!                                          exporter and resumption
//!                                          master secrets
//! either traffic secret ──▶ TrafficKey (key + IV) ──▶ RecordCipher
//!                       ──▶ FinishedKey (verify_data)
//! ApplicationTrafficSecret ──▶ next ApplicationTrafficSecret (KeyUpdate)
//! ```
//!
//! The hash is a type parameter: [`Sha256`] for `TLS_AES_128_GCM_SHA256`
//! and `TLS_CHACHA20_POLY1305_SHA256`, [`Sha384`] for
//! `TLS_AES_256_GCM_SHA384`. Record keys are derived for a [`Suite`],
//! which exists only for the suites whose hash is the schedule's, so a
//! key schedule cannot make keys for a suite of the other hash.
//! Transcript hashes are passed in as computed by the caller over the
//! handshake messages (§4.4.1), for which [`Transcript`] keeps the
//! running hash, including the synthetic `message_hash` that replaces the
//! first `ClientHello` after a `HelloRetryRequest`.
//!
//! Every secret is wiped when dropped, and `Debug` prints only the type.
//!
//! ```
//! use torajs_crypto::Digest;
//! use torajs_crypto::cpu::CpuFeatures;
//! use torajs_crypto::sha2::Sha256;
//! use torajs_tls::key_schedule::{EarlySecret, Suite};
//!
//! let shared_secret = [7u8; 32]; // from the key exchange
//! let hello_hash = Sha256::digest(b"ClientHello...ServerHello");
//! let hs = EarlySecret::<Sha256>::new().into_handshake_secret(&shared_secret);
//! let server_hs = hs.server_handshake_traffic_secret(&hello_hash);
//! let mut rx = server_hs
//!     .traffic_key(Suite::AES_128_GCM_SHA256)
//!     .record_cipher(CpuFeatures::compile_time());
//! # let _ = &mut rx;
//! let finished = server_hs.finished_key();
//! let verify_data = finished.verify_data(&hello_hash);
//! assert!(finished.verify(&hello_hash, &verify_data).is_ok());
//!
//! // after the server's Finished, the master secret and what comes of it
//! let master = hs.into_master_secret();
//! let finished_hash = Sha256::digest(b"ClientHello...server Finished");
//! let exporter = master.exporter_master_secret(&finished_hash);
//! assert_eq!(exporter.as_bytes().len(), 32);
//! assert_ne!(exporter.as_bytes(), master.as_bytes());
//! ```
//!
//! Only application traffic secrets have further generations; a
//! handshake traffic secret has no `next`:
//!
//! ```compile_fail,E0599
//! use torajs_crypto::sha2::Sha256;
//! use torajs_tls::key_schedule::EarlySecret;
//!
//! let hs = EarlySecret::<Sha256>::new().into_handshake_secret(&[7; 32]);
//! let _ = hs.server_handshake_traffic_secret(&[0; 32]).next();
//! ```
//!
//! A suite of the other hash does not compile:
//!
//! ```compile_fail,E0308
//! use torajs_crypto::sha2::Sha256;
//! use torajs_tls::key_schedule::{EarlySecret, Suite};
//!
//! let hs = EarlySecret::<Sha256>::new().into_handshake_secret(&[7; 32]);
//! let secret = hs.server_handshake_traffic_secret(&[0; 32]);
//! let _ = secret.traffic_key(Suite::AES_256_GCM_SHA384);
//! ```

mod exporter;
mod secret;
mod suite;
mod traffic;
mod transcript;

use torajs_crypto::Digest;
use torajs_crypto::sha2::{Sha256, Sha384};

pub(crate) use exporter::export_keying_material;
pub use secret::Secret;
use secret::labels;
pub use suite::Suite;
pub use traffic::{ApplicationTrafficSecret, FinishedKey, HandshakeTrafficSecret, TrafficKey};
pub use transcript::Transcript;

/// A hash TLS 1.3 runs its key schedule with: [`Sha256`] or [`Sha384`].
///
/// The trait is sealed; it cannot be implemented outside this crate.
/// Code that serves both hashes is generic over it:
///
/// ```
/// use torajs_crypto::sha2::{Sha256, Sha384};
/// use torajs_tls::CipherSuite;
/// use torajs_tls::key_schedule::{EarlySecret, HashAlgorithm, Suite};
///
/// /// The length of the handshake secret's record key under `suite`.
/// fn key_len<H: HashAlgorithm>(suite: CipherSuite) -> Result<usize, torajs_tls::Error> {
///     let suite = Suite::<H>::try_from(suite)?;
///     let hs = EarlySecret::<H>::new().into_handshake_secret(&[7; 32]);
///     let empty = H::digest(b"");
///     let key = hs.client_handshake_traffic_secret(&empty).traffic_key(suite);
///     Ok(key.key().len())
/// }
///
/// assert_eq!(key_len::<Sha256>(CipherSuite::Aes128GcmSha256)?, 16);
/// assert_eq!(key_len::<Sha384>(CipherSuite::Aes256GcmSha384)?, 32);
/// assert!(key_len::<Sha384>(CipherSuite::Aes128GcmSha256).is_err());
/// # Ok::<(), torajs_tls::Error>(())
/// ```
pub trait HashAlgorithm: Digest + sealed::Sealed {}

impl HashAlgorithm for Sha256 {}
impl HashAlgorithm for Sha384 {}

pub(crate) mod sealed {
    use torajs_crypto::Digest;
    use torajs_crypto::sha2::{Sha256, Sha384};

    use crate::cipher_suite::HashId;
    use crate::client::ServerFlight;

    /// A server flight with its hash type made concrete.
    #[derive(Debug)]
    pub enum ByHash<'c, V> {
        Sha256(ServerFlight<'c, Sha256, V>),
        Sha384(ServerFlight<'c, Sha384, V>),
    }

    pub trait Sealed {
        /// `Hash.length` as the one-byte length prefix of a hash-valued
        /// `HkdfLabel` context.
        const LEN_PREFIX: &'static [u8; 1];
        /// The hash this type is.
        const ID: HashId;

        /// `flight`, under the concrete hash type `Self` is.
        fn by_hash<V>(flight: ServerFlight<'_, Self, V>) -> ByHash<'_, V>
        where
            Self: super::HashAlgorithm;
    }

    impl Sealed for Sha256 {
        const LEN_PREFIX: &'static [u8; 1] = &[32];
        const ID: HashId = HashId::Sha256;

        fn by_hash<V>(flight: ServerFlight<'_, Self, V>) -> ByHash<'_, V> {
            ByHash::Sha256(flight)
        }
    }

    impl Sealed for Sha384 {
        const LEN_PREFIX: &'static [u8; 1] = &[48];
        const ID: HashId = HashId::Sha384;

        fn by_hash<V>(flight: ServerFlight<'_, Self, V>) -> ByHash<'_, V> {
            ByHash::Sha384(flight)
        }
    }

    const _: () = assert!(Sha256::LEN_PREFIX[0] as usize == Sha256::OUTPUT_LEN);
    const _: () = assert!(Sha384::LEN_PREFIX[0] as usize == Sha384::OUTPUT_LEN);
    const _: () = assert!(Sha384::OUTPUT_LEN == super::MAX_HASH_LEN);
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
    pub fn client_handshake_traffic_secret(
        &self,
        transcript_hash: &H::Output,
    ) -> HandshakeTrafficSecret<H> {
        HandshakeTrafficSecret::from_secret(self.0.derive(&labels::C_HS_TRAFFIC, transcript_hash))
    }

    /// `server_handshake_traffic_secret`:
    /// `Derive-Secret(., "s hs traffic", ClientHello...ServerHello)`.
    #[must_use]
    pub fn server_handshake_traffic_secret(
        &self,
        transcript_hash: &H::Output,
    ) -> HandshakeTrafficSecret<H> {
        HandshakeTrafficSecret::from_secret(self.0.derive(&labels::S_HS_TRAFFIC, transcript_hash))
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
    ) -> ApplicationTrafficSecret<H> {
        ApplicationTrafficSecret::from_secret(self.0.derive(&labels::C_AP_TRAFFIC, transcript_hash))
    }

    /// `server_application_traffic_secret_0`:
    /// `Derive-Secret(., "s ap traffic", ClientHello...server Finished)`.
    #[must_use]
    pub fn server_application_traffic_secret(
        &self,
        transcript_hash: &H::Output,
    ) -> ApplicationTrafficSecret<H> {
        ApplicationTrafficSecret::from_secret(self.0.derive(&labels::S_AP_TRAFFIC, transcript_hash))
    }

    /// `exporter_master_secret`:
    /// `Derive-Secret(., "exp master", ClientHello...server Finished)`.
    #[must_use]
    pub fn exporter_master_secret(&self, transcript_hash: &H::Output) -> Secret<H> {
        self.0.derive(&labels::EXP_MASTER, transcript_hash)
    }

    /// `resumption_master_secret`:
    /// `Derive-Secret(., "res master", ClientHello...client Finished)`.
    #[must_use]
    pub fn resumption_master_secret(&self, transcript_hash: &H::Output) -> Secret<H> {
        self.0.derive(&labels::RES_MASTER, transcript_hash)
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
