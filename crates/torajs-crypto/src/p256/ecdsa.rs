//! ECDSA verification on P-256 (FIPS 186-5 §6.4.2) and the two signature
//! encodings: DER, which TLS 1.3 and X.509 carry, and the fixed-length
//! `r || s` of IEEE P1363, which WebCrypto uses.
#![forbid(unsafe_code)]

use core::fmt;

use super::params::P256;
use super::{ELEMENT_LEN, PublicKey};
use crate::ec::{Curve, der, sig};

/// Upper bound on the length of a DER-encoded [`Signature`]: the sequence
/// header and two integers of up to `ELEMENT_LEN + 1` bytes with their
/// headers.
pub const MAX_DER_LEN: usize = 2 + 2 * (3 + ELEMENT_LEN);

/// The signature was rejected: it is not strict DER or not
/// `2 * ELEMENT_LEN` bytes, `r` or `s` lies outside `[1, n - 1]`, or it
/// does not match the public key and digest. The cases share one error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidSignature;

impl fmt::Display for InvalidSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid P-256 signature")
    }
}

impl core::error::Error for InvalidSignature {}

/// An ECDSA signature `(r, s)` with both values in `[1, n - 1]`. Public
/// data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signature {
    // big-endian
    r: [u8; ELEMENT_LEN],
    s: [u8; ELEMENT_LEN],
}

impl Signature {
    /// Reads the IEEE P1363 form used by WebCrypto: `r || s`, each
    /// `ELEMENT_LEN` big-endian bytes.
    ///
    /// # Errors
    ///
    /// [`InvalidSignature`] when `r` or `s` is zero or not below `n`.
    pub fn from_bytes(bytes: &[u8; 2 * ELEMENT_LEN]) -> Result<Self, InvalidSignature> {
        let (r, s) = bytes.split_at(ELEMENT_LEN);
        Self::from_parts(r, s)
    }

    /// The IEEE P1363 form, `r || s`.
    pub fn to_bytes(&self) -> [u8; 2 * ELEMENT_LEN] {
        let mut out = [0u8; 2 * ELEMENT_LEN];
        out[..ELEMENT_LEN].copy_from_slice(&self.r);
        out[ELEMENT_LEN..].copy_from_slice(&self.s);
        out
    }

    /// Reads the DER `ECDSA-Sig-Value` (`SEQUENCE { r INTEGER, s INTEGER }`,
    /// SEC1 v2 §C.5), the form of TLS 1.3 CertificateVerify and X.509.
    ///
    /// # Errors
    ///
    /// [`InvalidSignature`] for any BER that is not DER (long or
    /// indefinite lengths where the short form fits, redundant leading
    /// zeros), negative integers, other tags, bytes after the sequence,
    /// and `r` or `s` that is zero or not below `n`.
    pub fn from_der(der: &[u8]) -> Result<Self, InvalidSignature> {
        let (r, s) = der::decode(der, ELEMENT_LEN).ok_or(InvalidSignature)?;
        Self::from_parts(r, s)
    }

    /// Writes the DER encoding to `out` and returns the part written, at
    /// most [`MAX_DER_LEN`] bytes.
    pub fn to_der<'a>(&self, out: &'a mut [u8; MAX_DER_LEN]) -> &'a [u8] {
        let n = der::encode(&self.r, &self.s, out);
        &out[..n]
    }

    /// Big-endian magnitudes of at most `ELEMENT_LEN` bytes each.
    fn from_parts(r: &[u8], s: &[u8]) -> Result<Self, InvalidSignature> {
        let mut out = Signature {
            r: [0; ELEMENT_LEN],
            s: [0; ELEMENT_LEN],
        };
        out.r[ELEMENT_LEN - r.len()..].copy_from_slice(r);
        out.s[ELEMENT_LEN - s.len()..].copy_from_slice(s);
        for v in [&out.r, &out.s] {
            sig::decode_scalar::<P256, 4>(v).ok_or(InvalidSignature)?;
        }
        Ok(out)
    }
}

impl PublicKey {
    /// Verifies an ECDSA signature over `digest`, the already-hashed
    /// message. The leftmost 256 bits of a longer digest are used and a
    /// shorter one is taken whole (FIPS 186-5 §6.4.2); the value is
    /// reduced mod `n`.
    ///
    /// Signatures, digests and public keys are public; verification makes
    /// no constant-time claim.
    ///
    /// # Errors
    ///
    /// [`InvalidSignature`] when the signature does not match.
    pub fn verify(&self, digest: &[u8], sig: &Signature) -> Result<(), InvalidSignature> {
        let order = &P256::ORDER;
        // the range of r and s was checked when the signature was built
        let (r, _) = order.decode_be(&sig.r);
        let (s, _) = order.decode_be(&sig.s);
        sig::verify(&self.point(), digest, &r, &s)
            .then_some(())
            .ok_or(InvalidSignature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha2::sha256;
    use crate::testutil::unhex;

    const N: &str = "ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551";
    const N_MINUS_1: &str = "ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632550";

    fn p1363(r: &str, s: &str) -> Result<Signature, InvalidSignature> {
        let bytes: [u8; 64] = unhex(&std::format!("{r}{s}")).try_into().unwrap();
        Signature::from_bytes(&bytes)
    }

    fn one() -> std::string::String {
        std::format!("{:064x}", 1)
    }

    /// RFC 6979 A.2.5, P-256 with SHA-256, message "sample".
    fn rfc6979() -> (PublicKey, Signature) {
        let q = PublicKey::from_sec1(&unhex(
            "0460fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb6\
             7903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299",
        ))
        .unwrap();
        let sig = p1363(
            "efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716",
            "f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8",
        )
        .unwrap();
        (q, sig)
    }

    #[test]
    fn rfc6979_vector_verifies() {
        let (q, sig) = rfc6979();
        assert_eq!(q.verify(&sha256(b"sample"), &sig), Ok(()));
        assert_eq!(q.verify(&sha256(b"test"), &sig), Err(InvalidSignature));
        // only the leftmost 256 bits of a longer digest count
        let mut long = [0x5au8; 48];
        long[..32].copy_from_slice(&sha256(b"sample"));
        assert_eq!(q.verify(&long, &sig), Ok(()));
        let swapped = Signature { r: sig.s, s: sig.r };
        assert_eq!(
            q.verify(&sha256(b"sample"), &swapped),
            Err(InvalidSignature)
        );
    }

    #[test]
    fn short_digest_is_taken_whole() {
        // signed over 16 zero bytes || a0..af with the RFC 6979 key
        let (q, _) = rfc6979();
        let sig = p1363(
            "9fad84aeae08bbef7f010014d82cef6a09de2b0cf871b5ce0c4f1d13a59a5934",
            "0ae671c26019058d086745adf627f39fa22a125117b592f9db34964fc3b773d5",
        )
        .unwrap();
        let tail: [u8; 16] = core::array::from_fn(|i| 0xa0 + i as u8);
        let mut full = [0u8; 32];
        full[16..].copy_from_slice(&tail);
        assert_eq!(q.verify(&full, &sig), Ok(()));
        assert_eq!(q.verify(&tail, &sig), Ok(()));
        assert_eq!(q.verify(&tail[1..], &sig), Err(InvalidSignature));
    }

    #[test]
    fn range_of_r_and_s() {
        let (one, zero, ff) = (one(), std::format!("{:064x}", 0), "ff".repeat(32));
        let (one, zero, ff) = (one.as_str(), zero.as_str(), ff.as_str());
        assert!(p1363(one, N_MINUS_1).is_ok());
        assert!(p1363(N_MINUS_1, one).is_ok());
        for (r, s) in [(zero, one), (one, zero), (N, one), (one, N), (ff, one)] {
            assert_eq!(p1363(r, s), Err(InvalidSignature), "{r} {s}");
        }
        // the same bounds through DER
        let der_n = unhex(&std::format!("3026022100{N}020101"));
        assert_eq!(Signature::from_der(&der_n), Err(InvalidSignature));
        assert_eq!(
            Signature::from_der(&unhex("3006020100020101")),
            Err(InvalidSignature)
        );
        let der_ok = unhex(&std::format!("3026022100{N_MINUS_1}020101"));
        assert!(Signature::from_der(&der_ok).is_ok());
    }

    #[test]
    fn encodings_round_trip() {
        let (_, sig) = rfc6979();
        assert_eq!(Signature::from_bytes(&sig.to_bytes()), Ok(sig));
        let mut buf = [0u8; MAX_DER_LEN];
        let der = sig.to_der(&mut buf);
        // both values have their top bit set, so both take a zero byte
        assert_eq!(der.len(), MAX_DER_LEN);
        assert_eq!(&der[..5], &[0x30, 0x46, 0x02, 0x21, 0x00]);
        assert_eq!(Signature::from_der(der), Ok(sig));
        let small = p1363(&one(), &std::format!("{:064x}", 0x7f)).unwrap();
        let mut buf = [0u8; MAX_DER_LEN];
        assert_eq!(small.to_der(&mut buf), unhex("300602010102017f"));
        assert_eq!(Signature::from_der(&unhex("300602010102017f")), Ok(small));
    }
}
