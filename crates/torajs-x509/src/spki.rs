//! `SubjectPublicKeyInfo` (RFC 5280 §4.1.2.7) for the key types the crate
//! verifies signatures with.

use torajs_crypto::{p256, p384};

use crate::der::Reader;
use crate::{Error, oid};

/// The encoding of an ASN.1 `NULL`, the only parameters `rsaEncryption`
/// and the PKCS #1 v1.5 signature algorithms may carry.
pub(crate) const NULL: &[u8] = &[0x05, 0x00];

/// A public key decoded from a `SubjectPublicKeyInfo`. An RSA key stays
/// as its modulus and exponent: the checks of `rsa::PublicKey::new` and
/// its Montgomery setup run only once the algorithm is known to apply.
#[derive(Debug)]
pub(crate) enum PublicKey<'a> {
    P256(p256::PublicKey),
    P384(p384::PublicKey),
    Rsa { n: &'a [u8], e: &'a [u8] },
}

/// Reads an `AlgorithmIdentifier` and returns the algorithm and the whole
/// encoding of the parameters, `None` when they are absent.
pub(crate) fn read_algorithm<'a>(
    r: &mut Reader<'a>,
) -> Result<(&'a [u8], Option<&'a [u8]>), Error> {
    r.read_sequence(|r| {
        let algorithm = r.read_oid()?;
        let params = if r.is_empty() {
            None
        } else {
            Some(r.read_tlv()?.2)
        };
        Ok((algorithm, params))
    })
}

/// Decodes a whole `SubjectPublicKeyInfo`.
///
/// Accepted: `id-ecPublicKey` with a `namedCurve` of `secp256r1` or
/// `secp384r1` and an uncompressed or compressed SEC1 point (RFC 5480
/// §2.1.1 and §2.2: `specifiedCurve` and `implicitCurve` must not be used,
/// the compressed form may be supported), and `rsaEncryption` with `NULL`
/// parameters (RFC 4055 §1.2). The RSA modulus size is left to
/// `rsa::PublicKey::new` (1024 to 4096 bits); a stricter floor is the
/// caller's policy. An `id-RSASSA-PSS` key is refused: its parameters
/// would restrict the signatures the key may make, which no caller asks
/// for yet.
pub(crate) fn parse(spki: &[u8]) -> Result<PublicKey<'_>, Error> {
    Reader::read_all(spki, |r| {
        r.read_sequence(|r| {
            let (algorithm, params) = read_algorithm(r)?;
            let key = r.read_bit_string_bytes()?;
            match algorithm {
                oid::EC_PUBLIC_KEY => {
                    let curve = params.ok_or(Error::UnsupportedPublicKey)?;
                    // explicit curve parameters are a SEQUENCE and fail here
                    let curve = Reader::read_all(curve, |r| r.read_oid())
                        .map_err(|_| Error::UnsupportedPublicKey)?;
                    ec_key(curve, key)
                }
                oid::RSA_ENCRYPTION if params == Some(NULL) => rsa_key(key),
                _ => Err(Error::UnsupportedPublicKey),
            }
        })
    })
}

fn ec_key(curve: &[u8], point: &[u8]) -> Result<PublicKey<'static>, Error> {
    let key = match curve {
        oid::SECP256R1 => p256::PublicKey::from_sec1(point).ok().map(PublicKey::P256),
        oid::SECP384R1 => p384::PublicKey::from_sec1(point).ok().map(PublicKey::P384),
        _ => None,
    };
    key.ok_or(Error::UnsupportedPublicKey)
}

// RSAPublicKey ::= SEQUENCE { modulus INTEGER, publicExponent INTEGER }
// (RFC 8017 §A.1.1)
fn rsa_key(der: &[u8]) -> Result<PublicKey<'_>, Error> {
    let (n, e) = Reader::read_all(der, |r| {
        r.read_sequence(|r| Ok((r.read_nonnegative_integer()?, r.read_nonnegative_integer()?)))
    })?;
    Ok(PublicKey::Rsa { n, e })
}

#[cfg(test)]
mod tests;
