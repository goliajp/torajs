//! `ECPrivateKey` (RFC 5915 §3) for P-256 and P-384.

use core::fmt;

use torajs_crypto::{p256, p384};

use super::PrivateKey;
use crate::der::Reader;
use crate::{Error, oid};

/// An elliptic-curve private key: the scalar as `N` big-endian bytes (32
/// for P-256, 48 for P-384), checked to lie in `[1, n - 1]`, and the
/// optional public key the `ECPrivateKey` carries.
///
/// `scalar()` has the type `torajs_crypto`'s `p256::SecretKey::from_bytes`
/// (or `p384::`) takes; see the [module documentation](super) for an
/// example.
#[derive(Clone, Copy)]
pub struct EcPrivateKey<'a, const N: usize> {
    scalar: &'a [u8; N],
    public_key: Option<&'a [u8]>,
}

impl<'a, const N: usize> EcPrivateKey<'a, N> {
    /// The private scalar, big-endian, `N` bytes.
    #[must_use]
    pub const fn scalar(&self) -> &'a [u8; N] {
        self.scalar
    }

    /// The SEC1 point in the `publicKey` field of the `ECPrivateKey`, when
    /// present. Already checked to be the scalar's public key.
    #[must_use]
    pub const fn public_key(&self) -> Option<&'a [u8]> {
        self.public_key
    }
}

impl<const N: usize> fmt::Debug for EcPrivateKey<'_, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EcPrivateKey")
            .field("scalar", &"..")
            .field("public_key", &self.public_key)
            .finish()
    }
}

/// Decodes the `privateKey` octets of an `id-ecPublicKey` key, with the
/// algorithm parameters and the v2 `publicKey` of the outer structure.
pub(super) fn parse<'a>(
    params: Option<&'a [u8]>,
    der: &'a [u8],
    outer_public: Option<&'a [u8]>,
) -> Result<PrivateKey<'a>, Error> {
    let params = params.ok_or(Error::UnsupportedPrivateKeyAlgorithm)?;
    // explicit curve parameters are a SEQUENCE and fail here
    let curve = Reader::read_all(params, |r| r.read_oid())
        .map_err(|_| Error::UnsupportedPrivateKeyAlgorithm)?;
    match curve {
        oid::SECP256R1 => {
            let key = read::<32>(der, curve)?;
            check_p256(&key, outer_public)?;
            Ok(PrivateKey::P256(key))
        }
        oid::SECP384R1 => {
            let key = read::<48>(der, curve)?;
            check_p384(&key, outer_public)?;
            Ok(PrivateKey::P384(key))
        }
        _ => Err(Error::UnsupportedPrivateKeyAlgorithm),
    }
}

// ECPrivateKey ::= SEQUENCE {
//   version INTEGER { ecPrivkeyVer1(1) }, privateKey OCTET STRING,
//   parameters [0] ECParameters OPTIONAL, publicKey [1] BIT STRING OPTIONAL }
fn read<'a, const N: usize>(der: &'a [u8], curve: &[u8]) -> Result<EcPrivateKey<'a, N>, Error> {
    Reader::read_all(der, |r| {
        r.read_sequence(|r| {
            if r.read_u64()? != 1 {
                return Err(Error::UnsupportedPrivateKeyVersion);
            }
            // RFC 5915 §3: the octet string is ceiling(log2(n) / 8) long
            let scalar = <&[u8; N]>::try_from(r.read_octet_string()?)
                .map_err(|_| Error::InvalidPrivateKey)?;
            // RFC 5915 §3: when present, the parameters name the same curve
            // as the PKCS #8 algorithm; a SEQUENCE (explicit parameters) or
            // NULL (implicitCurve) is a different curve as well
            if let Some(inner) = r.read_optional_explicit(0, |r| Ok(r.read_tlv()?.2))?
                && Reader::read_all(inner, |r| r.read_oid()).ok() != Some(curve)
            {
                return Err(Error::PrivateKeyCurveMismatch);
            }
            let public_key = r.read_optional_explicit(1, Reader::read_bit_string_bytes)?;
            Ok(EcPrivateKey { scalar, public_key })
        })
    })
}

macro_rules! check {
    ($name:ident, $curve:ident) => {
        // the scalar is in [1, n - 1], and each public key given is its own
        fn $name(
            key: &EcPrivateKey<'_, { $curve::ELEMENT_LEN }>,
            outer: Option<&[u8]>,
        ) -> Result<(), Error> {
            let secret =
                $curve::SecretKey::from_bytes(key.scalar).map_err(|_| Error::InvalidPrivateKey)?;
            if key.public_key.is_none() && outer.is_none() {
                return Ok(());
            }
            let derived = secret.public_key();
            for sec1 in [key.public_key, outer].into_iter().flatten() {
                let given =
                    $curve::PublicKey::from_sec1(sec1).map_err(|_| Error::UnsupportedPublicKey)?;
                if given != derived {
                    return Err(Error::PublicKeyMismatch);
                }
            }
            Ok(())
        }
    };
}

check!(check_p256, p256);
check!(check_p384, p384);
