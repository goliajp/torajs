//! [`CipherSuite`], the cipher suites of TLS 1.3 (RFC 8446 §B.4) and,
//! with the `tls12` feature, the ECDHE AEAD suites of TLS 1.2.

use core::fmt;

use crate::error::Error;
use crate::record::AeadAlgorithm;
use crate::registry::ProtocolVersion;

/// A cipher suite: an AEAD and the hash of the key schedule. The crate
/// implements three TLS 1.3 suites (§B.4); `TLS_AES_128_CCM_SHA256` and
/// `TLS_AES_128_CCM_8_SHA256` are not offered. With the `tls12` feature
/// it also implements six TLS 1.2 suites: ECDHE key exchange signed with
/// ECDSA or RSA, and AES-GCM (RFC 5289) or ChaCha20-Poly1305 (RFC 7905);
/// [`version`](Self::version) tells the two kinds apart.
///
/// [`key_schedule::Suite`](crate::key_schedule::Suite) is the same choice
/// tied to the hash type, for deriving record keys.
///
/// ```
/// use torajs_tls::CipherSuite;
/// use torajs_tls::record::AeadAlgorithm;
///
/// let suite = CipherSuite::from_code(0x1303).ok_or(torajs_tls::Error::DecodeError)?;
/// assert_eq!(suite, CipherSuite::ChaCha20Poly1305Sha256);
/// assert_eq!(suite.aead(), AeadAlgorithm::ChaCha20Poly1305);
/// assert_eq!(suite.to_string(), "TLS_CHACHA20_POLY1305_SHA256");
/// assert_eq!(CipherSuite::try_from(0x1302), Ok(CipherSuite::Aes256GcmSha384));
/// # Ok::<(), torajs_tls::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CipherSuite {
    /// `TLS_AES_128_GCM_SHA256` (0x1301).
    Aes128GcmSha256,
    /// `TLS_AES_256_GCM_SHA384` (0x1302).
    Aes256GcmSha384,
    /// `TLS_CHACHA20_POLY1305_SHA256` (0x1303).
    ChaCha20Poly1305Sha256,
    /// `TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256` (0xc02b), TLS 1.2.
    #[cfg(feature = "tls12")]
    EcdheEcdsaAes128GcmSha256,
    /// `TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256` (0xc02f), TLS 1.2.
    #[cfg(feature = "tls12")]
    EcdheRsaAes128GcmSha256,
    /// `TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256` (0xcca9), TLS 1.2.
    #[cfg(feature = "tls12")]
    EcdheEcdsaChaCha20Poly1305Sha256,
    /// `TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256` (0xcca8), TLS 1.2.
    #[cfg(feature = "tls12")]
    EcdheRsaChaCha20Poly1305Sha256,
    /// `TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384` (0xc02c), TLS 1.2.
    #[cfg(feature = "tls12")]
    EcdheEcdsaAes256GcmSha384,
    /// `TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384` (0xc030), TLS 1.2.
    #[cfg(feature = "tls12")]
    EcdheRsaAes256GcmSha384,
}

impl CipherSuite {
    /// The suites a client offers by default, most preferred first:
    /// AES-128-GCM, ChaCha20-Poly1305, AES-256-GCM.
    pub const DEFAULT: &'static [CipherSuite] = &[
        CipherSuite::Aes128GcmSha256,
        CipherSuite::ChaCha20Poly1305Sha256,
        CipherSuite::Aes256GcmSha384,
    ];

    /// The TLS 1.2 suites a client offers by default, most preferred
    /// first, in the order of [`DEFAULT`](Self::DEFAULT): AES-128-GCM,
    /// ChaCha20-Poly1305, AES-256-GCM, ECDSA before RSA within each.
    #[cfg(feature = "tls12")]
    pub const DEFAULT_TLS12: &'static [CipherSuite] = &[
        CipherSuite::EcdheEcdsaAes128GcmSha256,
        CipherSuite::EcdheRsaAes128GcmSha256,
        CipherSuite::EcdheEcdsaChaCha20Poly1305Sha256,
        CipherSuite::EcdheRsaChaCha20Poly1305Sha256,
        CipherSuite::EcdheEcdsaAes256GcmSha384,
        CipherSuite::EcdheRsaAes256GcmSha384,
    ];

    /// The suite's two-byte code point.
    #[must_use]
    pub const fn code(self) -> u16 {
        match self {
            CipherSuite::Aes128GcmSha256 => 0x1301,
            CipherSuite::Aes256GcmSha384 => 0x1302,
            CipherSuite::ChaCha20Poly1305Sha256 => 0x1303,
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheEcdsaAes128GcmSha256 => 0xc02b,
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheRsaAes128GcmSha256 => 0xc02f,
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheEcdsaChaCha20Poly1305Sha256 => 0xcca9,
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheRsaChaCha20Poly1305Sha256 => 0xcca8,
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheEcdsaAes256GcmSha384 => 0xc02c,
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheRsaAes256GcmSha384 => 0xc030,
        }
    }

    /// The suite with code point `code`, or `None` for a suite this crate
    /// does not implement.
    #[must_use]
    pub const fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0x1301 => CipherSuite::Aes128GcmSha256,
            0x1302 => CipherSuite::Aes256GcmSha384,
            0x1303 => CipherSuite::ChaCha20Poly1305Sha256,
            #[cfg(feature = "tls12")]
            0xc02b => CipherSuite::EcdheEcdsaAes128GcmSha256,
            #[cfg(feature = "tls12")]
            0xc02f => CipherSuite::EcdheRsaAes128GcmSha256,
            #[cfg(feature = "tls12")]
            0xcca9 => CipherSuite::EcdheEcdsaChaCha20Poly1305Sha256,
            #[cfg(feature = "tls12")]
            0xcca8 => CipherSuite::EcdheRsaChaCha20Poly1305Sha256,
            #[cfg(feature = "tls12")]
            0xc02c => CipherSuite::EcdheEcdsaAes256GcmSha384,
            #[cfg(feature = "tls12")]
            0xc030 => CipherSuite::EcdheRsaAes256GcmSha384,
            _ => return None,
        })
    }

    /// The AEAD that protects records under this suite.
    #[must_use]
    pub const fn aead(self) -> AeadAlgorithm {
        match self {
            CipherSuite::Aes128GcmSha256 => AeadAlgorithm::Aes128Gcm,
            CipherSuite::Aes256GcmSha384 => AeadAlgorithm::Aes256Gcm,
            CipherSuite::ChaCha20Poly1305Sha256 => AeadAlgorithm::ChaCha20Poly1305,
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheEcdsaAes128GcmSha256 | CipherSuite::EcdheRsaAes128GcmSha256 => {
                AeadAlgorithm::Aes128Gcm
            }
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheEcdsaChaCha20Poly1305Sha256
            | CipherSuite::EcdheRsaChaCha20Poly1305Sha256 => AeadAlgorithm::ChaCha20Poly1305,
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheEcdsaAes256GcmSha384 | CipherSuite::EcdheRsaAes256GcmSha384 => {
                AeadAlgorithm::Aes256Gcm
            }
        }
    }

    /// The protocol version the suite belongs to.
    #[must_use]
    pub const fn version(self) -> ProtocolVersion {
        match self {
            CipherSuite::Aes128GcmSha256
            | CipherSuite::Aes256GcmSha384
            | CipherSuite::ChaCha20Poly1305Sha256 => ProtocolVersion::Tls13,
            #[cfg(feature = "tls12")]
            _ => ProtocolVersion::Tls12,
        }
    }

    /// The length of the suite's hash: 32 for SHA-256, 48 for SHA-384.
    #[must_use]
    pub const fn hash_len(self) -> usize {
        match self.hash_id() {
            HashId::Sha256 => 32,
            HashId::Sha384 => 48,
        }
    }

    /// The hash of the suite's key schedule, or of its PRF for a TLS 1.2
    /// suite: the one place a suite is mapped to its hash.
    pub(crate) const fn hash_id(self) -> HashId {
        match self {
            CipherSuite::Aes128GcmSha256 | CipherSuite::ChaCha20Poly1305Sha256 => HashId::Sha256,
            CipherSuite::Aes256GcmSha384 => HashId::Sha384,
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheEcdsaAes128GcmSha256
            | CipherSuite::EcdheRsaAes128GcmSha256
            | CipherSuite::EcdheEcdsaChaCha20Poly1305Sha256
            | CipherSuite::EcdheRsaChaCha20Poly1305Sha256 => HashId::Sha256,
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheEcdsaAes256GcmSha384 | CipherSuite::EcdheRsaAes256GcmSha384 => {
                HashId::Sha384
            }
        }
    }
}

/// Whether every suite of `suites` is a TLS 1.3 one.
pub(crate) fn all_tls13(suites: &[CipherSuite]) -> bool {
    suites
        .iter()
        .all(|s| matches!(s.version(), ProtocolVersion::Tls13))
}

/// Which hash a cipher suite, or a
/// [`HashAlgorithm`](crate::key_schedule::HashAlgorithm), is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashId {
    /// SHA-256.
    Sha256,
    /// SHA-384.
    Sha384,
}

impl From<CipherSuite> for u16 {
    fn from(suite: CipherSuite) -> u16 {
        suite.code()
    }
}

impl TryFrom<u16> for CipherSuite {
    type Error = Error;

    /// # Errors
    ///
    /// [`Error::IllegalParameter`] for a suite this crate does not
    /// implement.
    fn try_from(code: u16) -> Result<Self, Error> {
        CipherSuite::from_code(code).ok_or(Error::IllegalParameter)
    }
}

impl fmt::Display for CipherSuite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CipherSuite::Aes128GcmSha256 => "TLS_AES_128_GCM_SHA256",
            CipherSuite::Aes256GcmSha384 => "TLS_AES_256_GCM_SHA384",
            CipherSuite::ChaCha20Poly1305Sha256 => "TLS_CHACHA20_POLY1305_SHA256",
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheEcdsaAes128GcmSha256 => "TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256",
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheRsaAes128GcmSha256 => "TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256",
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheEcdsaChaCha20Poly1305Sha256 => {
                "TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256"
            }
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheRsaChaCha20Poly1305Sha256 => {
                "TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256"
            }
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheEcdsaAes256GcmSha384 => "TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384",
            #[cfg(feature = "tls12")]
            CipherSuite::EcdheRsaAes256GcmSha384 => "TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384",
        })
    }
}
