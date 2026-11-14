//! `RSAPrivateKey` (RFC 8017 §A.1.2) and the parameters of an
//! `id-RSASSA-PSS` key (RFC 4055 §3.1).

use core::fmt;

use crate::der::Reader;
use crate::spki::read_algorithm;
use crate::{Error, oid};

/// A two-prime RSA private key: each component as its big-endian
/// magnitude, with no leading zero byte, borrowed from the input.
///
/// The components are checked to be positive, minimally encoded
/// integers; whether they make a consistent key is not checked.
#[derive(Clone, Copy)]
pub struct RsaPrivateKey<'a> {
    n: &'a [u8],
    e: &'a [u8],
    d: &'a [u8],
    p: &'a [u8],
    q: &'a [u8],
    dp: &'a [u8],
    dq: &'a [u8],
    qinv: &'a [u8],
}

impl<'a> RsaPrivateKey<'a> {
    /// The modulus `n`.
    #[must_use]
    pub const fn modulus(&self) -> &'a [u8] {
        self.n
    }

    /// The public exponent `e`.
    #[must_use]
    pub const fn public_exponent(&self) -> &'a [u8] {
        self.e
    }

    /// The private exponent `d`.
    #[must_use]
    pub const fn private_exponent(&self) -> &'a [u8] {
        self.d
    }

    /// The first prime factor `p`.
    #[must_use]
    pub const fn prime1(&self) -> &'a [u8] {
        self.p
    }

    /// The second prime factor `q`.
    #[must_use]
    pub const fn prime2(&self) -> &'a [u8] {
        self.q
    }

    /// `d mod (p - 1)`.
    #[must_use]
    pub const fn exponent1(&self) -> &'a [u8] {
        self.dp
    }

    /// `d mod (q - 1)`.
    #[must_use]
    pub const fn exponent2(&self) -> &'a [u8] {
        self.dq
    }

    /// The CRT coefficient `q^-1 mod p`.
    #[must_use]
    pub const fn coefficient(&self) -> &'a [u8] {
        self.qinv
    }

    /// Decodes the `privateKey` octets of an RSA key and checks the v2
    /// `publicKey`, a DER `RSAPublicKey`, against its modulus and exponent.
    pub(super) fn parse(der: &'a [u8], outer_public: Option<&[u8]>) -> Result<Self, Error> {
        let key = Reader::read_all(der, |r| r.read_sequence(read_key))?;
        if let Some(public) = outer_public {
            let (n, e) = Reader::read_all(public, |r| {
                r.read_sequence(|r| Ok((positive(r)?, positive(r)?)))
            })
            .map_err(|_| Error::UnsupportedPublicKey)?;
            if (n, e) != (key.n, key.e) {
                return Err(Error::PublicKeyMismatch);
            }
        }
        Ok(key)
    }
}

impl fmt::Debug for RsaPrivateKey<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RsaPrivateKey")
            .field("modulus", &self.n)
            .field("public_exponent", &self.e)
            .finish_non_exhaustive()
    }
}

// RSAPrivateKey ::= SEQUENCE {
//   version Version, modulus, publicExponent, privateExponent, prime1,
//   prime2, exponent1, exponent2, coefficient INTEGER,
//   otherPrimeInfos OtherPrimeInfos OPTIONAL }
// with Version ::= INTEGER { two-prime(0), multi(1) }; otherPrimeInfos is
// present exactly when the version is multi, so a two-prime key that
// carries it fails as trailing data
fn read_key<'a>(r: &mut Reader<'a>) -> Result<RsaPrivateKey<'a>, Error> {
    match r.read_u64()? {
        0 => {}
        1 => return Err(Error::MultiPrimeRsaPrivateKey),
        _ => return Err(Error::UnsupportedPrivateKeyVersion),
    }
    Ok(RsaPrivateKey {
        n: positive(r)?,
        e: positive(r)?,
        d: positive(r)?,
        p: positive(r)?,
        q: positive(r)?,
        dp: positive(r)?,
        dq: positive(r)?,
        qinv: positive(r)?,
    })
}

fn positive<'a>(r: &mut Reader<'a>) -> Result<&'a [u8], Error> {
    match r.read_nonnegative_integer()? {
        [0] => Err(Error::InvalidPrivateKey),
        magnitude => Ok(magnitude),
    }
}

/// Checks the structure of `RSASSA-PSS-params` given as the parameters of
/// an `id-RSASSA-PSS` key and returns them unchanged.
///
/// RSASSA-PSS-params ::= SEQUENCE {
///   hashAlgorithm [0] HashAlgorithm DEFAULT sha1,
///   maskGenAlgorithm [1] MaskGenAlgorithm DEFAULT mgf1SHA1,
///   saltLength [2] INTEGER DEFAULT 20,
///   trailerField [3] TrailerField DEFAULT trailerFieldBC }
pub(super) fn check_pss_params(params: &[u8]) -> Result<&[u8], Error> {
    Reader::read_all(params, |r| {
        r.read_sequence(|r| {
            r.read_optional_explicit(0, read_algorithm)?;
            if let Some((mgf, hash)) = r.read_optional_explicit(1, read_algorithm)? {
                let hash = hash.ok_or(Error::UnsupportedPrivateKeyAlgorithm)?;
                if mgf != oid::MGF1 {
                    return Err(Error::UnsupportedPrivateKeyAlgorithm);
                }
                Reader::read_all(hash, |r| read_algorithm(r).map(drop))?;
            }
            r.read_optional_explicit(2, Reader::read_u64)?;
            // RFC 4055 §3.1: the only trailer field is 1
            if r.read_optional_explicit(3, Reader::read_u64)?.unwrap_or(1) != 1 {
                return Err(Error::UnsupportedPrivateKeyAlgorithm);
            }
            Ok(())
        })
    })?;
    Ok(params)
}
