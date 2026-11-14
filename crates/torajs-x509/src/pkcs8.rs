//! Unencrypted private keys in PKCS #8 form: `OneAsymmetricKey` (RFC 5958
//! §2), whose version 1 is the `PrivateKeyInfo` of RFC 5208.
//!
//! [`OneAsymmetricKey::from_der`] reads the DER encoding in place and
//! decodes the key inside it for the algorithms a TLS server signs with:
//!
//! | `privateKeyAlgorithm` | inner key | result |
//! |---|---|---|
//! | `id-ecPublicKey`, `namedCurve` `secp256r1` | `ECPrivateKey` (RFC 5915 §3) | [`PrivateKey::P256`] |
//! | `id-ecPublicKey`, `namedCurve` `secp384r1` | `ECPrivateKey` | [`PrivateKey::P384`] |
//! | `rsaEncryption`, parameters `NULL` | `RSAPrivateKey` (RFC 8017 §A.1.2) | [`PrivateKey::Rsa`] |
//! | `id-RSASSA-PSS`, parameters absent or `RSASSA-PSS-params` | `RSAPrivateKey` | [`PrivateKey::RsaPss`] |
//!
//! Any other algorithm (Ed25519, X25519, DSA, other curves) is refused
//! with [`Error::UnsupportedPrivateKeyAlgorithm`]. Encrypted keys
//! (`EncryptedPrivateKeyInfo`) are not read.
//!
//! An elliptic-curve scalar comes out as an array of the length
//! `torajs_crypto`'s `SecretKey::from_bytes` takes, already checked to lie
//! in `[1, n - 1]`, so building the signing key cannot fail:
//!
//! ```
//! use torajs_crypto::p256::SecretKey;
//! use torajs_x509::oid;
//! use torajs_x509::pkcs8::{OneAsymmetricKey, PrivateKey, Version};
//!
//! // PrivateKeyInfo { 0, { id-ecPublicKey, secp256r1 }, ECPrivateKey { 1, d } }
//! let mut der = vec![0x30, 0x41, 0x02, 0x01, 0x00, 0x30, 0x13, 0x06, 0x07];
//! der.extend_from_slice(oid::EC_PUBLIC_KEY);
//! der.extend_from_slice(&[0x06, 0x08]);
//! der.extend_from_slice(oid::SECP256R1);
//! der.extend_from_slice(&[0x04, 0x27, 0x30, 0x25, 0x02, 0x01, 0x01, 0x04, 0x20]);
//! der.extend_from_slice(&[7; 32]);
//!
//! let key = OneAsymmetricKey::from_der(&der)?;
//! assert_eq!(key.version(), Version::V1);
//! let PrivateKey::P256(ec) = key.private_key() else {
//!     panic!("not a P-256 key");
//! };
//! let signing_key = SecretKey::from_bytes(ec.scalar()).expect("checked by from_der");
//! assert_eq!(signing_key.to_bytes(), [7; 32]);
//! # Ok::<(), torajs_x509::Error>(())
//! ```
//!
//! The types here borrow secret bytes from the caller's buffer and copy
//! nothing; wiping that buffer is the caller's job. Their `Debug` output
//! leaves the secret values out, and they do not implement `PartialEq`,
//! whose byte comparison would not run in constant time.

mod ec;
mod rsa;

pub use ec::EcPrivateKey;
pub use rsa::RsaPrivateKey;

use crate::der::{Reader, Tag};
use crate::spki::read_algorithm;
use crate::{Error, oid};

/// The `version` field of a `OneAsymmetricKey` (RFC 5958 §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Version {
    /// `v1` (0): the `PrivateKeyInfo` of RFC 5208, no public key.
    V1,
    /// `v2` (1): may carry the public key.
    V2,
}

/// The private key inside a `OneAsymmetricKey`, decoded by algorithm.
///
/// New variants are added as the crate learns more algorithms, so matching
/// on this type needs a wildcard arm.
#[non_exhaustive]
#[derive(Clone, Copy, Debug)]
pub enum PrivateKey<'a> {
    /// A P-256 key.
    P256(EcPrivateKey<'a, 32>),
    /// A P-384 key.
    P384(EcPrivateKey<'a, 48>),
    /// An `rsaEncryption` key, usable with any RSA signature scheme.
    Rsa(RsaPrivateKey<'a>),
    /// An `id-RSASSA-PSS` key: it may sign only with RSASSA-PSS (RFC 4055
    /// §1.2).
    RsaPss {
        /// The key itself.
        key: RsaPrivateKey<'a>,
        /// The whole DER `RSASSA-PSS-params` restricting the hash, mask
        /// generation function and minimum salt length of its signatures
        /// (RFC 4055 §3.1), or `None` when the key is not restricted. The
        /// structure is checked; honoring the restriction is the caller's.
        params: Option<&'a [u8]>,
    },
}

/// An unencrypted private key in PKCS #8 form (RFC 5958 §2), parsed in
/// place.
///
/// See the [module documentation](self) for an example.
#[derive(Clone, Copy, Debug)]
pub struct OneAsymmetricKey<'a> {
    version: Version,
    private_key: PrivateKey<'a>,
    public_key: Option<&'a [u8]>,
}

impl<'a> OneAsymmetricKey<'a> {
    /// Parses the DER encoding of a `OneAsymmetricKey` (a v1
    /// `PrivateKeyInfo` or a v2 key), which must fill `der`.
    ///
    /// `attributes` are skipped. A public key, in the v2 `publicKey` field
    /// or in the `publicKey` field of an `ECPrivateKey`, must be the one the
    /// private key gives; an RSA public key is compared on its modulus and
    /// exponent. The arithmetic of an RSA key (`n = p q` and so on) is not
    /// checked.
    ///
    /// # Errors
    ///
    /// - [`Error::BadDer`] or [`Error::TrailingData`] for input that is not
    ///   one DER `OneAsymmetricKey`, including a non-minimal or negative
    ///   `INTEGER` and a v1 key carrying `publicKey`.
    /// - [`Error::UnsupportedPrivateKeyVersion`] for a `version` other than
    ///   0 and 1, or an inner key version other than its standard's.
    /// - [`Error::UnsupportedPrivateKeyAlgorithm`] for an algorithm, curve
    ///   or parameters outside the table in the [module documentation](self).
    /// - [`Error::PrivateKeyCurveMismatch`] when an `ECPrivateKey` names a
    ///   different curve from the `privateKeyAlgorithm`.
    /// - [`Error::InvalidPrivateKey`] for a scalar of the wrong length or
    ///   outside `[1, n - 1]`, or an RSA component that is zero.
    /// - [`Error::MultiPrimeRsaPrivateKey`] for an RSA key with more than
    ///   two primes.
    /// - [`Error::UnsupportedPublicKey`] for a public key that does not
    ///   decode, and [`Error::PublicKeyMismatch`] for one that decodes to
    ///   another key.
    pub fn from_der(der: &'a [u8]) -> Result<Self, Error> {
        let (version, algorithm, params, inner, public_key) =
            Reader::read_all(der, |r| r.read_sequence(read_fields))?;
        let private_key = match algorithm {
            oid::EC_PUBLIC_KEY => ec::parse(params, inner, public_key)?,
            oid::RSA_ENCRYPTION if params == Some(crate::spki::NULL) => {
                PrivateKey::Rsa(RsaPrivateKey::parse(inner, public_key)?)
            }
            oid::RSASSA_PSS => PrivateKey::RsaPss {
                key: RsaPrivateKey::parse(inner, public_key)?,
                params: params.map(rsa::check_pss_params).transpose()?,
            },
            _ => return Err(Error::UnsupportedPrivateKeyAlgorithm),
        };
        Ok(OneAsymmetricKey {
            version,
            private_key,
            public_key,
        })
    }

    /// The `version` field.
    #[must_use]
    pub const fn version(&self) -> Version {
        self.version
    }

    /// The private key.
    #[must_use]
    pub const fn private_key(&self) -> PrivateKey<'a> {
        self.private_key
    }

    /// The contents of the v2 `publicKey` field: a SEC1 point for an
    /// elliptic-curve key, a DER `RSAPublicKey` for an RSA key. Already
    /// checked against the private key.
    #[must_use]
    pub const fn public_key(&self) -> Option<&'a [u8]> {
        self.public_key
    }
}

type Fields<'a> = (
    Version,
    &'a [u8],
    Option<&'a [u8]>,
    &'a [u8],
    Option<&'a [u8]>,
);

// OneAsymmetricKey ::= SEQUENCE {
//   version Version, privateKeyAlgorithm AlgorithmIdentifier,
//   privateKey OCTET STRING, attributes [0] IMPLICIT Attributes OPTIONAL,
//   ..., [[2: publicKey [1] IMPLICIT BIT STRING OPTIONAL ]], ... }
fn read_fields<'a>(r: &mut Reader<'a>) -> Result<Fields<'a>, Error> {
    let version = match r.read_u64()? {
        0 => Version::V1,
        1 => Version::V2,
        _ => return Err(Error::UnsupportedPrivateKeyVersion),
    };
    let (algorithm, params) = read_algorithm(r)?;
    let inner = r.read_octet_string()?;
    r.read_optional(Tag::context_constructed(0))?;
    let public_key = match r.read_optional(Tag::context_primitive(1))? {
        // RFC 5958 §2: version is v2 when publicKey is present
        Some(_) if version == Version::V1 => return Err(Error::BadDer),
        // a key is whole bytes: the unused-bit count must be zero
        Some([0, key @ ..]) => Some(key),
        Some(_) => return Err(Error::BadDer),
        None => None,
    };
    Ok((version, algorithm, params, inner, public_key))
}
