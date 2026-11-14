//! RSA signatures over SHA-256, SHA-384 or SHA-512: RSASSA-PSS (RFC 8017
//! §8.1) and RSASSA-PKCS1-v1_5 (§8.2), verification with a [`PublicKey`]
//! and generation with a [`PrivateKey`].
//!
//! ```
//! use torajs_crypto::rsa::{InvalidSignature, PublicKey};
//! use torajs_crypto::sha2::{Sha256, sha256};
//!
//! # fn main() -> Result<(), Box<dyn core::error::Error>> {
//! # fn unhex(s: &str) -> Result<Vec<u8>, core::num::ParseIntError> {
//! #     let s: String = s.split_whitespace().collect();
//! #     (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16)).collect()
//! # }
//! # let modulus = unhex(
//! #     "cb840ae404e8519a0c9afb8f70c1e006894b4d9dfdc12b466577eff23729624f
//! #      bb7455c826eda7b683de87fbe36648ae123fd34bfee024a9311ca2bf11156aa0
//! #      a9c334e0465d6ab231395e78ef29b8a9b97c71a8abfd0c4b30b2339cb6f6c707
//! #      768c23c1b74c7ae3a6e1456ef4327258ebde7e36c2bf4a6deceb38cee223ab17",
//! # )?;
//! # let signature = unhex(
//! #     "43ffee0a56e4776feebb999ccfd9a6a2a66069592226a33a786813125ee39f82
//! #      1e3e8bfae4eca3de99f2ec0972717afb6f9bfc82c6884553b6a82c40949994da
//! #      c02181431b956604a63771c7e7a378e340f4c11a9942577c043dd75dcfb907f9
//! #      d252cd279425f85452dcfdb9383097fbe347ddf28ec7dfcdc51d43c2f044e91a",
//! # )?;
//! // the modulus and exponent of a certificate or a JWK, big-endian
//! let key = PublicKey::new(&modulus, &[0x01, 0x00, 0x01])?;
//! assert_eq!(key.modulus_len(), 128);
//!
//! // `signature` is a PKCS#1 v1.5 signature of "abc" with SHA-256
//! key.verify_pkcs1v15::<Sha256>(&sha256(b"abc"), &signature)?;
//! assert_eq!(
//!     key.verify_pkcs1v15::<Sha256>(&sha256(b"abd"), &signature),
//!     Err(InvalidSignature),
//! );
//!
//! // PSS takes the salt length too (TLS 1.3: the hash length); a PKCS#1
//! // v1.5 signature is not a PSS one
//! assert_eq!(
//!     key.verify_pss::<Sha256>(&sha256(b"abc"), 32, &signature),
//!     Err(InvalidSignature),
//! );
//! # Ok(())
//! # }
//! ```
//!
//! Signing takes a [`PrivateKey`]; its documentation has an example.
//!
//! There is no encryption and no key generation. Moduli of 1024 to 4096
//! bits and odd public exponents from 3 to 2^64 - 1 are accepted. All the
//! arithmetic runs on the stack, in Montgomery form, with the constants of
//! each modulus computed once when the key is built. Verification handles
//! public data only and is not constant-time. Signing is: the CRT
//! exponentiations use fixed 4-bit windows with every table entry read
//! for each window, the input is blinded with a fresh random factor, and
//! each signature is checked against the public key before it is
//! returned, so a fault cannot leak a prime.
#![forbid(unsafe_code)]

mod pkcs1v15;
mod private;
mod pss;
#[cfg(test)]
mod pss_tests;
mod sign;
#[cfg(test)]
mod sign_tests;
#[cfg(test)]
mod tests;

pub use private::{InvalidPrivateKey, PrivateKey};
pub use sign::SignError;

use core::cmp::Ordering;
use core::fmt;

use crate::Digest;
use crate::bn::nat::{MAX_LIMBS, Modulus, Nat};

/// The smallest accepted modulus, in bits.
pub const MIN_MODULUS_BITS: usize = 1024;

/// The largest accepted modulus, in bits.
pub const MAX_MODULUS_BITS: usize = 64 * MAX_LIMBS;

/// The bytes are not an accepted RSA public key: the modulus is even or
/// outside [`MIN_MODULUS_BITS`]`..=`[`MAX_MODULUS_BITS`], or the exponent is
/// even, below 3 or above `2^64 - 1`.
///
/// ```
/// use torajs_crypto::rsa::{InvalidPublicKey, PublicKey};
///
/// // an even modulus is refused
/// assert_eq!(PublicKey::new(&[0x80; 256], &[1, 0, 1]), Err(InvalidPublicKey));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InvalidPublicKey;

impl fmt::Display for InvalidPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid RSA public key")
    }
}

impl core::error::Error for InvalidPublicKey {}

/// The signature does not verify. Malformed signatures (wrong length,
/// value not below the modulus) and mismatching ones are not told apart.
///
/// See the [module documentation](crate::rsa) for an example.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InvalidSignature;

impl fmt::Display for InvalidSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid RSA signature")
    }
}

impl core::error::Error for InvalidSignature {}

/// An RSA public key `(n, e)` with the Montgomery constants of `n`
/// precomputed. Public data; about 1 KiB, so it is `Clone` but not `Copy`.
///
/// See the [module documentation](crate::rsa) for an example.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PublicKey {
    modulus: Modulus,
    e: u64,
}

impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PublicKey")
            .field("modulus_bits", &self.modulus.modulus().bits())
            .field("exponent", &self.e)
            .finish()
    }
}

impl PublicKey {
    /// Builds a key from the big-endian modulus `n` and public exponent
    /// `e`, as a certificate or a JWK carries them; leading zero bytes are
    /// ignored in both.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidPublicKey`] when `n` is even or its bit length is
    /// outside [`MIN_MODULUS_BITS`]`..=`[`MAX_MODULUS_BITS`], or when `e`
    /// is even, below 3 or does not fit in 64 bits.
    pub fn new(n: &[u8], e: &[u8]) -> Result<Self, InvalidPublicKey> {
        let n = Nat::from_be_bytes(n).ok_or(InvalidPublicKey)?;
        if !(MIN_MODULUS_BITS..=MAX_MODULUS_BITS).contains(&n.bits()) || !n.is_odd() {
            return Err(InvalidPublicKey);
        }
        let start = e.iter().position(|&b| b != 0).unwrap_or(e.len());
        let e = &e[start..];
        if e.len() > 8 {
            return Err(InvalidPublicKey);
        }
        let e = e.iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b));
        if e < 3 || e & 1 == 0 {
            return Err(InvalidPublicKey);
        }
        Ok(PublicKey {
            modulus: Modulus::new(&n),
            e,
        })
    }

    /// The modulus length `k` in bytes (RFC 8017 §8.2.2); a signature must
    /// be exactly this long.
    #[must_use]
    pub fn modulus_len(&self) -> usize {
        self.modulus.modulus().bits().div_ceil(8)
    }

    /// Verifies an RSASSA-PKCS1-v1_5 signature (RFC 8017 §8.2.2) over the
    /// already computed hash `digest` of the message.
    ///
    /// The signature must be exactly [`modulus_len`](Self::modulus_len)
    /// bytes and below the modulus. The recovered encoded message is
    /// compared whole with `0x00 0x01 0xff… 0x00 || DigestInfo || digest`,
    /// so no variant of the `DigestInfo` encoding other than the one of
    /// RFC 8017 §9.2 is accepted (not even the one without the `NULL`
    /// parameters).
    ///
    /// # Errors
    ///
    /// Returns [`InvalidSignature`] when the signature does not verify.
    pub fn verify_pkcs1v15<D: Digest>(
        &self,
        digest: &D::Output,
        sig: &[u8],
    ) -> Result<(), InvalidSignature> {
        pkcs1v15::verify::<D>(self, digest.as_ref(), sig)
    }

    /// Verifies an RSASSA-PSS signature (RFC 8017 §8.1.2) over the already
    /// computed hash `digest` of the message, with MGF1 over the same hash
    /// and a salt of exactly `salt_len` bytes.
    ///
    /// The salt length is not guessed from the signature: the caller
    /// states it (TLS 1.3 requires the hash length, RFC 8446 §4.2.3; an
    /// X.509 `RSASSA-PSS-params` carries it). Parameters whose mask hash
    /// differs from the message hash, or whose trailer field is not `0xbc`,
    /// are not supported. The signature must be exactly
    /// [`modulus_len`](Self::modulus_len) bytes and below the modulus, and
    /// the encoded message is `modBits - 1` bits long, as RFC 8017 §8.1.2
    /// prescribes.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidSignature`] when the signature does not verify,
    /// including when `salt_len` is too large for the modulus.
    pub fn verify_pss<D: Digest>(
        &self,
        digest: &D::Output,
        salt_len: usize,
        sig: &[u8],
    ) -> Result<(), InvalidSignature> {
        pss::verify::<D>(self, digest.as_ref(), salt_len, sig)
    }

    /// `s^e mod n` as `k` big-endian bytes in `out`, for a signature `sig`
    /// of exactly `k` bytes whose value is below `n`.
    fn recover(&self, sig: &[u8], out: &mut [u8]) -> Result<(), InvalidSignature> {
        if sig.len() != self.modulus_len() {
            return Err(InvalidSignature);
        }
        let s = Nat::from_be_bytes(sig).ok_or(InvalidSignature)?;
        if s.cmp_value(self.modulus.modulus()) != Ordering::Less {
            return Err(InvalidSignature);
        }
        self.modulus.pow_pub(&s, self.e).encode_be(out);
        Ok(())
    }
}
