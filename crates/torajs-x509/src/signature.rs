//! Signature algorithms and their dispatch to `torajs-crypto`.

use torajs_crypto::Digest;
use torajs_crypto::sha2::{Sha256, Sha384, Sha512};
use torajs_crypto::{p256, p384, rsa};

use crate::der::Reader;
use crate::spki::{self, NULL, PublicKey, read_algorithm};
use crate::{Error, oid};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hash {
    Sha256,
    Sha384,
    Sha512,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SigAlg {
    Ecdsa(Hash),
    RsaPkcs1(Hash),
    RsaPss(Hash),
}

const ECDSA: [(&[u8], Hash); 3] = [
    (oid::ECDSA_WITH_SHA256, Hash::Sha256),
    (oid::ECDSA_WITH_SHA384, Hash::Sha384),
    (oid::ECDSA_WITH_SHA512, Hash::Sha512),
];

const RSA_PKCS1: [(&[u8], Hash); 3] = [
    (oid::SHA256_WITH_RSA_ENCRYPTION, Hash::Sha256),
    (oid::SHA384_WITH_RSA_ENCRYPTION, Hash::Sha384),
    (oid::SHA512_WITH_RSA_ENCRYPTION, Hash::Sha512),
];

const HASHES: [(&[u8], Hash); 3] = [
    (oid::SHA256, Hash::Sha256),
    (oid::SHA384, Hash::Sha384),
    (oid::SHA512, Hash::Sha512),
];

fn lookup(table: &[(&[u8], Hash)], id: &[u8]) -> Option<Hash> {
    table.iter().find(|(o, _)| *o == id).map(|&(_, h)| h)
}

impl Hash {
    const fn output_len(self) -> u64 {
        match self {
            Hash::Sha256 => 32,
            Hash::Sha384 => 48,
            Hash::Sha512 => 64,
        }
    }
}

impl SigAlg {
    /// Decodes a whole signature `AlgorithmIdentifier`.
    pub(crate) fn parse(der: &[u8]) -> Result<SigAlg, Error> {
        let (id, params) = Reader::read_all(der, read_algorithm)?;
        // RFC 5758 §3.2: the ECDSA identifiers carry no parameters
        if let Some(h) = lookup(&ECDSA, id) {
            return match params {
                None => Ok(SigAlg::Ecdsa(h)),
                Some(_) => Err(Error::UnsupportedSignatureAlgorithm),
            };
        }
        // RFC 4055 §5: parameters are NULL, and must be accepted when absent
        if let Some(h) = lookup(&RSA_PKCS1, id) {
            return match params {
                None | Some(NULL) => Ok(SigAlg::RsaPkcs1(h)),
                Some(_) => Err(Error::UnsupportedSignatureAlgorithm),
            };
        }
        if id == oid::RSASSA_PSS {
            let params = params.ok_or(Error::UnsupportedSignatureAlgorithm)?;
            return Reader::read_all(params, read_pss_params).map(SigAlg::RsaPss);
        }
        Err(Error::UnsupportedSignatureAlgorithm)
    }
}

/// `RSASSA-PSS-params` (RFC 4055 §3.1), restricted to the one shape this
/// crate verifies: SHA-256, SHA-384 or SHA-512, MGF1 over the same hash, a
/// salt as long as the hash, and the trailer field 1. Every field but the
/// trailer field has a SHA-1 default, so all three must be present.
fn read_pss_params(r: &mut Reader<'_>) -> Result<Hash, Error> {
    r.read_sequence(|r| {
        let hash = r
            .read_optional_explicit(0, read_hash_algorithm)?
            .ok_or(Error::UnsupportedSignatureAlgorithm)?;
        let mgf_hash = r
            .read_optional_explicit(1, |r| {
                r.read_sequence(|r| {
                    if r.read_oid()? != oid::MGF1 {
                        return Err(Error::UnsupportedSignatureAlgorithm);
                    }
                    read_hash_algorithm(r)
                })
            })?
            .ok_or(Error::UnsupportedSignatureAlgorithm)?;
        let salt_len = r
            .read_optional_explicit(2, Reader::read_u64)?
            .ok_or(Error::UnsupportedSignatureAlgorithm)?;
        // RFC 4055 §3.1: an explicit trailer field of 1 must be accepted
        let trailer = r.read_optional_explicit(3, Reader::read_u64)?.unwrap_or(1);
        if mgf_hash != hash || salt_len != hash.output_len() || trailer != 1 {
            return Err(Error::UnsupportedSignatureAlgorithm);
        }
        Ok(hash)
    })
}

// RFC 4055 §2.1: the parameters of a SHA-2 identifier are absent or NULL
fn read_hash_algorithm(r: &mut Reader<'_>) -> Result<Hash, Error> {
    let (id, params) = read_algorithm(r)?;
    match (lookup(&HASHES, id), params) {
        (Some(h), None | Some(NULL)) => Ok(h),
        _ => Err(Error::UnsupportedSignatureAlgorithm),
    }
}

/// Verifies `sig` over `msg` with the algorithm `alg` and the public key
/// `spki`, as the `signatureAlgorithm`, `subjectPublicKeyInfo` and
/// `signatureValue` fields of a certificate carry them.
///
/// - `alg` is the whole DER `AlgorithmIdentifier` (tag and length
///   included).
/// - `spki` is the whole DER `SubjectPublicKeyInfo`.
/// - `msg` is the signed data itself, not its hash.
/// - `sig` is the contents of the signature `BIT STRING`: the DER
///   `ECDSA-Sig-Value` for ECDSA, the raw signature for RSA.
///
/// Accepted algorithms: ECDSA with SHA-256, SHA-384 or SHA-512 over a
/// P-256 or P-384 key; RSASSA-PKCS1-v1_5 and RSASSA-PSS with SHA-256,
/// SHA-384 or SHA-512 over an RSA key of 1024 to 4096 bits. RSASSA-PSS
/// takes MGF1 over the message hash and a salt as long as the hash.
///
/// MD5 and SHA-1 are refused because the specifications forbid them
/// (RFC 8446 §4.4.2.4, CA/Browser Forum Baseline Requirements §7.1.3.2).
/// SHA-224, Ed25519, P-521, `id-RSASSA-PSS` public keys and RSA moduli
/// above 4096 bits are not yet supported and are refused as well.
///
/// Any accepted hash goes with any accepted curve: P-256 with SHA-384 or
/// SHA-512 and P-384 with SHA-256 or SHA-512 pass at this layer. The
/// stricter pairing of TLS 1.3 (RFC 8446 §4.2.3) and the Baseline
/// Requirements, like a minimum RSA modulus size, is the caller's policy.
///
/// ```
/// use torajs_x509::{Error, verify_signature};
///
/// // sha1WithRSAEncryption, NULL parameters
/// let alg = [
///     0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x05, 0x05, 0x00,
/// ];
/// assert_eq!(
///     verify_signature(&alg, &[], b"msg", &[]),
///     Err(Error::UnsupportedSignatureAlgorithm)
/// );
/// ```
///
/// # Errors
///
/// - [`Error::BadDer`] or [`Error::TrailingData`] when `alg` or `spki` is
///   not valid DER of its type.
/// - [`Error::UnsupportedSignatureAlgorithm`] for an algorithm, or
///   parameters, outside the accepted set.
/// - [`Error::UnsupportedPublicKey`] for a key type, curve or size outside
///   the accepted set, or a key value that is not a valid key.
/// - [`Error::UnsupportedSignatureAlgorithmForPublicKey`] when the
///   algorithm does not apply to the key (ECDSA with an RSA key, RSA with
///   an EC key).
/// - [`Error::InvalidSignatureForPublicKey`] when `sig` is malformed or
///   does not verify.
pub fn verify_signature(alg: &[u8], spki: &[u8], msg: &[u8], sig: &[u8]) -> Result<(), Error> {
    let alg = SigAlg::parse(alg)?;
    let key = spki::parse(spki)?;
    let verdict = match (alg, &key) {
        (SigAlg::Ecdsa(h), PublicKey::P256(k)) => {
            let sig =
                p256::Signature::from_der(sig).map_err(|_| Error::InvalidSignatureForPublicKey)?;
            let mut buf = [0u8; 64];
            k.verify(digest(h, msg, &mut buf), &sig).is_ok()
        }
        (SigAlg::Ecdsa(h), PublicKey::P384(k)) => {
            let sig =
                p384::Signature::from_der(sig).map_err(|_| Error::InvalidSignatureForPublicKey)?;
            let mut buf = [0u8; 64];
            k.verify(digest(h, msg, &mut buf), &sig).is_ok()
        }
        (SigAlg::RsaPkcs1(h), &PublicKey::Rsa { n, e }) => {
            let k = &rsa_key(n, e)?;
            match h {
                Hash::Sha256 => rsa_pkcs1::<Sha256>(k, msg, sig),
                Hash::Sha384 => rsa_pkcs1::<Sha384>(k, msg, sig),
                Hash::Sha512 => rsa_pkcs1::<Sha512>(k, msg, sig),
            }
        }
        (SigAlg::RsaPss(h), &PublicKey::Rsa { n, e }) => {
            let k = &rsa_key(n, e)?;
            match h {
                Hash::Sha256 => rsa_pss::<Sha256>(k, msg, sig),
                Hash::Sha384 => rsa_pss::<Sha384>(k, msg, sig),
                Hash::Sha512 => rsa_pss::<Sha512>(k, msg, sig),
            }
        }
        _ => return Err(Error::UnsupportedSignatureAlgorithmForPublicKey),
    };
    if verdict {
        Ok(())
    } else {
        Err(Error::InvalidSignatureForPublicKey)
    }
}

fn digest<'a>(h: Hash, msg: &[u8], out: &'a mut [u8; 64]) -> &'a [u8] {
    fn put<D: Digest>(msg: &[u8], out: &mut [u8]) -> usize {
        let d = D::digest(msg);
        out[..D::OUTPUT_LEN].copy_from_slice(d.as_ref());
        D::OUTPUT_LEN
    }
    let n = match h {
        Hash::Sha256 => put::<Sha256>(msg, out),
        Hash::Sha384 => put::<Sha384>(msg, out),
        Hash::Sha512 => put::<Sha512>(msg, out),
    };
    &out[..n]
}

fn rsa_key(n: &[u8], e: &[u8]) -> Result<rsa::PublicKey, Error> {
    rsa::PublicKey::new(n, e).map_err(|_| Error::UnsupportedPublicKey)
}

fn rsa_pkcs1<D: Digest>(key: &rsa::PublicKey, msg: &[u8], sig: &[u8]) -> bool {
    key.verify_pkcs1v15::<D>(&D::digest(msg), sig).is_ok()
}

fn rsa_pss<D: Digest>(key: &rsa::PublicKey, msg: &[u8], sig: &[u8]) -> bool {
    key.verify_pss::<D>(&D::digest(msg), D::OUTPUT_LEN, sig)
        .is_ok()
}
