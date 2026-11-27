//! [`SigningKey`], the private key a server or a client signs its
//! `CertificateVerify` with (§4.4.3).

use core::fmt;

use torajs_crypto::Digest;
use torajs_crypto::rand::EntropySource;
use torajs_crypto::rsa::{self, SignError};
use torajs_crypto::sha2::{Sha256, Sha384, Sha512};
use torajs_crypto::{p256, p384};
use torajs_x509::der::Reader as DerReader;
use torajs_x509::oid;
use torajs_x509::pkcs8::{OneAsymmetricKey, PrivateKey};

use crate::error::Error;
use crate::registry::SignatureScheme;

/// Longest RSA modulus a server key may have, in bits: the longest a
/// client of this crate accepts.
const MAX_RSA_BITS: usize = 4096;

/// Shortest RSA modulus a server key may have, in bits, as mainstream
/// implementations and CA rules ask.
const MIN_RSA_BITS: usize = 2048;

/// Longest signature this crate makes: an RSA one at [`MAX_RSA_BITS`].
pub(crate) const MAX_SIGNATURE_LEN: usize = MAX_RSA_BITS / 8;

/// The private key of an end-entity certificate, a server's or a
/// client's: ECDSA on P-256
/// or P-384, or RSA (`rsaEncryption`) of 2048 to 4096 bits, which signs
/// with RSASSA-PSS, as TLS 1.3 requires of a `CertificateVerify`
/// (§4.2.3).
///
/// A key is read from its unencrypted PKCS #8 form (RFC 5958), the
/// `-----BEGIN PRIVATE KEY-----` of a PEM file once decoded. An
/// `id-RSASSA-PSS` key is refused: its certificate asks for the
/// `rsa_pss_pss_*` schemes, which this crate does not implement.
///
/// The key is wiped on drop; `Debug` prints only its kind.
///
/// ```
/// use torajs_tls::Error;
/// use torajs_tls::server::SigningKey;
///
/// // a version-0 PrivateKeyInfo whose algorithm is not one this crate signs with
/// let der = [0x30, 0x0b, 0x02, 0x01, 0x00, 0x30, 0x04, 0x06, 0x02, 0x2a, 0x03, 0x04, 0x00];
/// assert_eq!(SigningKey::from_pkcs8_der(&der).err(), Some(Error::InvalidConfig));
/// ```
pub struct SigningKey {
    inner: Inner,
}

// the key lives where the caller puts it, without an allocator, so the
// RSA variant cannot be boxed
#[allow(clippy::large_enum_variant)]
enum Inner {
    P256(p256::SecretKey),
    P384(p384::SecretKey),
    Rsa(rsa::PrivateKey),
}

impl fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.inner {
            Inner::P256(_) => "P-256",
            Inner::P384(_) => "P-384",
            Inner::Rsa(_) => "RSA",
        };
        f.debug_struct("SigningKey")
            .field("kind", &kind)
            .finish_non_exhaustive()
    }
}

impl SigningKey {
    /// Reads an unencrypted PKCS #8 private key (RFC 5958) from its DER
    /// encoding. An RSA key is checked for consistency
    /// ([`rsa::PrivateKey::new`]).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when `der` is not such a key, or holds a
    /// key of another kind than the ones listed on [`SigningKey`].
    pub fn from_pkcs8_der(der: &[u8]) -> Result<Self, Error> {
        let key = OneAsymmetricKey::from_der(der).map_err(|_| Error::InvalidConfig)?;
        let inner = match key.private_key() {
            PrivateKey::P256(k) => Inner::P256(
                p256::SecretKey::from_bytes(k.scalar()).map_err(|_| Error::InvalidConfig)?,
            ),
            PrivateKey::P384(k) => Inner::P384(
                p384::SecretKey::from_bytes(k.scalar()).map_err(|_| Error::InvalidConfig)?,
            ),
            PrivateKey::Rsa(k) => {
                // the modulus comes without a leading zero byte
                let n = k.modulus();
                let bits = n
                    .first()
                    .map_or(0, |&b| n.len() * 8 - b.leading_zeros() as usize);
                if bits < MIN_RSA_BITS {
                    return Err(Error::InvalidConfig);
                }
                let key = rsa::PrivateKey::new(
                    k.modulus(),
                    k.public_exponent(),
                    k.prime1(),
                    k.prime2(),
                    k.exponent1(),
                    k.exponent2(),
                    k.coefficient(),
                )
                .map_err(|_| Error::InvalidConfig)?;
                if key.modulus_len() > MAX_SIGNATURE_LEN {
                    return Err(Error::InvalidConfig);
                }
                Inner::Rsa(key)
            }
            _ => return Err(Error::InvalidConfig),
        };
        Ok(SigningKey { inner })
    }

    /// The schemes the key signs a `CertificateVerify` with, in the order
    /// the server prefers them: the ECDSA scheme of its curve, or the
    /// RSASSA-PSS schemes whose hash and salt fit its modulus.
    ///
    /// ```
    /// use torajs_tls::SignatureScheme;
    /// use torajs_tls::server::SigningKey;
    ///
    /// /// Whether a client that lists `offered` can be answered with `key`.
    /// fn usable(key: &SigningKey, offered: &[SignatureScheme]) -> bool {
    ///     key.schemes().any(|s| offered.contains(&s))
    /// }
    /// ```
    pub fn schemes(&self) -> impl Iterator<Item = SignatureScheme> + '_ {
        let all: &'static [SignatureScheme] = match self.inner {
            Inner::P256(_) => &[SignatureScheme::EcdsaSecp256r1Sha256],
            Inner::P384(_) => &[SignatureScheme::EcdsaSecp384r1Sha384],
            Inner::Rsa(_) => &[
                SignatureScheme::RsaPssRsaeSha256,
                SignatureScheme::RsaPssRsaeSha384,
                SignatureScheme::RsaPssRsaeSha512,
            ],
        };
        all.iter().copied().filter(|&s| self.fits(s))
    }

    /// Whether a PSS signature with `scheme`'s hash and a salt of the same
    /// length fits the modulus (RFC 8017 §9.1.1: `emLen >= 2 hLen + 2`).
    fn fits(&self, scheme: SignatureScheme) -> bool {
        let Inner::Rsa(key) = &self.inner else {
            return true;
        };
        let hash_len = match scheme {
            SignatureScheme::RsaPssRsaeSha256 => 32,
            SignatureScheme::RsaPssRsaeSha384 => 48,
            _ => 64,
        };
        // emLen is k - 1 when the modulus bit length is 1 mod 8
        key.modulus_len() > 2 * hash_len + 2
    }

    /// The longest signature [`sign`](Self::sign) writes.
    pub(crate) fn max_signature_len(&self) -> usize {
        match &self.inner {
            Inner::P256(_) => p256::MAX_DER_LEN,
            Inner::P384(_) => p384::MAX_DER_LEN,
            Inner::Rsa(key) => key.modulus_len(),
        }
    }

    /// Signs `message` with `scheme`, one of [`schemes`](Self::schemes),
    /// into `out`; returns the length of the signature.
    pub(crate) fn sign(
        &self,
        scheme: SignatureScheme,
        message: &[u8],
        rng: &mut impl EntropySource,
        out: &mut [u8],
    ) -> Result<usize, Error> {
        match (&self.inner, scheme) {
            (Inner::P256(key), SignatureScheme::EcdsaSecp256r1Sha256) => {
                let sig = key
                    .sign(Sha256::digest(message).as_ref(), rng)
                    .map_err(|_| Error::SigningFailed)?;
                put(sig.to_der(&mut [0; p256::MAX_DER_LEN]), out)
            }
            (Inner::P384(key), SignatureScheme::EcdsaSecp384r1Sha384) => {
                let sig = key
                    .sign(Sha384::digest(message).as_ref(), rng)
                    .map_err(|_| Error::SigningFailed)?;
                put(sig.to_der(&mut [0; p384::MAX_DER_LEN]), out)
            }
            (Inner::Rsa(key), SignatureScheme::RsaPssRsaeSha256) => key
                .sign_pss::<Sha256>(&Sha256::digest(message), 32, rng, out)
                .map_err(sign_error),
            (Inner::Rsa(key), SignatureScheme::RsaPssRsaeSha384) => key
                .sign_pss::<Sha384>(&Sha384::digest(message), 48, rng, out)
                .map_err(sign_error),
            (Inner::Rsa(key), SignatureScheme::RsaPssRsaeSha512) => key
                .sign_pss::<Sha512>(&Sha512::digest(message), 64, rng, out)
                .map_err(sign_error),
            _ => Err(Error::SigningFailed),
        }
    }

    /// Whether `spki`, a DER `SubjectPublicKeyInfo`, holds this key's
    /// public key.
    pub(super) fn matches(&self, spki: &[u8]) -> bool {
        let Ok((algorithm, curve, key)) = read_spki(spki) else {
            return false;
        };
        match (&self.inner, algorithm, curve) {
            (Inner::P256(sk), oid::EC_PUBLIC_KEY, Some(oid::SECP256R1)) => {
                p256::PublicKey::from_sec1(key).is_ok_and(|pk| {
                    pk.to_sec1_uncompressed() == sk.public_key().to_sec1_uncompressed()
                })
            }
            (Inner::P384(sk), oid::EC_PUBLIC_KEY, Some(oid::SECP384R1)) => {
                p384::PublicKey::from_sec1(key).is_ok_and(|pk| {
                    pk.to_sec1_uncompressed() == sk.public_key().to_sec1_uncompressed()
                })
            }
            (Inner::Rsa(sk), oid::RSA_ENCRYPTION, _) => {
                read_rsa_public(key).is_ok_and(|pk| pk == *sk.public_key())
            }
            _ => false,
        }
    }
}

fn put(signature: &[u8], out: &mut [u8]) -> Result<usize, Error> {
    out.get_mut(..signature.len())
        .ok_or(Error::BufferTooSmall)?
        .copy_from_slice(signature);
    Ok(signature.len())
}

fn sign_error(error: SignError) -> Error {
    match error {
        SignError::BufferTooSmall => Error::BufferTooSmall,
        _ => Error::SigningFailed,
    }
}

type SpkiParts<'a> = (&'a [u8], Option<&'a [u8]>, &'a [u8]);

/// The algorithm, the named curve when there is one, and the key bits of
/// a `SubjectPublicKeyInfo`.
fn read_spki(spki: &[u8]) -> Result<SpkiParts<'_>, torajs_x509::Error> {
    DerReader::read_all(spki, |r| {
        r.read_sequence(|r| {
            let (algorithm, curve) = r.read_sequence(|r| {
                let algorithm = r.read_oid()?;
                let curve = if algorithm == oid::EC_PUBLIC_KEY {
                    Some(r.read_oid()?)
                } else {
                    // the NULL of rsaEncryption, or parameters of others
                    while !r.is_empty() {
                        r.read_tlv()?;
                    }
                    None
                };
                Ok((algorithm, curve))
            })?;
            Ok((algorithm, curve, r.read_bit_string_bytes()?))
        })
    })
}

fn read_rsa_public(der: &[u8]) -> Result<rsa::PublicKey, torajs_x509::Error> {
    let (n, e) = DerReader::read_all(der, |r| {
        r.read_sequence(|r| Ok((r.read_nonnegative_integer()?, r.read_nonnegative_integer()?)))
    })?;
    rsa::PublicKey::new(n, e).map_err(|_| torajs_x509::Error::UnsupportedPublicKey)
}
