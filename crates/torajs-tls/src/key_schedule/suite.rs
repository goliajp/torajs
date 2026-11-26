//! [`Suite`], a cipher suite tied to the hash of its key schedule.

use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;

use torajs_crypto::sha2::{Sha256, Sha384};

use super::HashAlgorithm;
use crate::cipher_suite::{CipherSuite, HashId};
use crate::error::Error;
use crate::record::AeadAlgorithm;
use crate::registry::ProtocolVersion;

/// A cipher suite whose hash is `H`: the value
/// [`ApplicationTrafficSecret::traffic_key`](super::ApplicationTrafficSecret::traffic_key)
/// derives record keys for.
///
/// Only the suites of RFC 8446 §B.4 exist, each for its own hash:
/// [`Suite::AES_128_GCM_SHA256`] and
/// [`Suite::CHACHA20_POLY1305_SHA256`] are `Suite<Sha256>`,
/// [`Suite::AES_256_GCM_SHA384`] is `Suite<Sha384>`. A key schedule over
/// one hash therefore cannot derive keys for a suite of the other.
///
/// ```
/// use torajs_tls::CipherSuite;
/// use torajs_tls::key_schedule::Suite;
///
/// let suite = Suite::CHACHA20_POLY1305_SHA256;
/// assert_eq!(suite.cipher_suite(), CipherSuite::ChaCha20Poly1305Sha256);
/// assert_eq!(Suite::from_cipher_suite(CipherSuite::Aes128GcmSha256), Some(Suite::AES_128_GCM_SHA256));
/// assert_eq!(Suite::<torajs_crypto::sha2::Sha384>::from_cipher_suite(CipherSuite::Aes128GcmSha256), None);
///
/// // the same with TryFrom, for generic code
/// let suite: Suite<torajs_crypto::sha2::Sha384> = CipherSuite::Aes256GcmSha384.try_into()?;
/// assert_eq!(suite, Suite::AES_256_GCM_SHA384);
/// # Ok::<(), torajs_tls::Error>(())
/// ```
pub struct Suite<H: HashAlgorithm> {
    suite: CipherSuite,
    hash: PhantomData<fn() -> H>,
}

impl Suite<Sha256> {
    /// `TLS_AES_128_GCM_SHA256`.
    pub const AES_128_GCM_SHA256: Self = Suite::new(CipherSuite::Aes128GcmSha256);
    /// `TLS_CHACHA20_POLY1305_SHA256`.
    pub const CHACHA20_POLY1305_SHA256: Self = Suite::new(CipherSuite::ChaCha20Poly1305Sha256);
}

impl Suite<Sha384> {
    /// `TLS_AES_256_GCM_SHA384`.
    pub const AES_256_GCM_SHA384: Self = Suite::new(CipherSuite::Aes256GcmSha384);
}

impl<H: HashAlgorithm> Suite<H> {
    const fn new(suite: CipherSuite) -> Self {
        Suite {
            suite,
            hash: PhantomData,
        }
    }

    /// `suite` when its hash is `H`, `None` otherwise.
    #[must_use]
    pub const fn from_cipher_suite(suite: CipherSuite) -> Option<Self> {
        // a TLS 1.2 suite shares a hash with a TLS 1.3 one, not the key
        // schedule
        if matches!(suite.version(), ProtocolVersion::Tls13)
            && matches!(
                (suite.hash_id(), H::ID),
                (HashId::Sha256, HashId::Sha256) | (HashId::Sha384, HashId::Sha384)
            )
        {
            Some(Suite::new(suite))
        } else {
            None
        }
    }

    /// The suite.
    #[must_use]
    pub const fn cipher_suite(self) -> CipherSuite {
        self.suite
    }

    /// The AEAD that protects records under the suite.
    #[must_use]
    pub const fn aead(self) -> AeadAlgorithm {
        self.suite.aead()
    }
}

impl<H: HashAlgorithm> From<Suite<H>> for CipherSuite {
    fn from(suite: Suite<H>) -> CipherSuite {
        suite.suite
    }
}

impl<H: HashAlgorithm> TryFrom<CipherSuite> for Suite<H> {
    type Error = Error;

    /// [`Suite::from_cipher_suite`], failing with [`Error::HashMismatch`]
    /// when the suite's hash is not `H`.
    fn try_from(suite: CipherSuite) -> Result<Self, Error> {
        Suite::from_cipher_suite(suite).ok_or(Error::HashMismatch)
    }
}

// written out because derives would bound `H` itself

impl<H: HashAlgorithm> Clone for Suite<H> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<H: HashAlgorithm> Copy for Suite<H> {}

impl<H: HashAlgorithm> PartialEq for Suite<H> {
    fn eq(&self, other: &Self) -> bool {
        self.suite == other.suite
    }
}

impl<H: HashAlgorithm> Eq for Suite<H> {}

impl<H: HashAlgorithm> Hash for Suite<H> {
    fn hash<S: Hasher>(&self, state: &mut S) {
        self.suite.hash(state);
    }
}

impl<H: HashAlgorithm> fmt::Debug for Suite<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Suite").field(&self.suite).finish()
    }
}
