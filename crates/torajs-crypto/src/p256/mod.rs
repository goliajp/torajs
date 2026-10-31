//! Elliptic-curve Diffie-Hellman (SEC1 v2 §3.3.1, NIST SP 800-56A) and
//! ECDSA signature verification (FIPS 186-5 §6.4.2) on P-256 (secp256r1).
//!
//! ```
//! use torajs_crypto::p256::{PublicKey, SecretKey};
//! use torajs_crypto::rand::{EntropyError, EntropySource};
//!
//! # struct Counter(u8);
//! # impl EntropySource for Counter {
//! #     fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
//! #         for b in buf {
//! #             self.0 = self.0.wrapping_add(1);
//! #             *b = self.0;
//! #         }
//! #         Ok(())
//! #     }
//! # }
//! # let mut rng = Counter(0);
//! let alice = SecretKey::generate(&mut rng).unwrap();
//! let bob = SecretKey::generate(&mut rng).unwrap();
//! // public keys travel as SEC1 bytes
//! let to_bob = alice.public_key().to_sec1_uncompressed();
//! let to_alice = bob.public_key().to_sec1_uncompressed();
//! let k1 = alice.agree(&PublicKey::from_sec1(&to_alice).unwrap());
//! let k2 = bob.agree(&PublicKey::from_sec1(&to_bob).unwrap());
//! assert_eq!(k1.as_bytes(), k2.as_bytes());
//! ```
//!
//! Points are added with complete projective formulas, so no input takes a
//! special-case path. The scalar multiplication is a 4-bit fixed window
//! that reads its whole table for every window through masked selects; the
//! secret scalar never decides a branch or an index. Public keys are
//! checked when decoded: [`PublicKey::from_sec1`] rejects coordinates of
//! `p` or more, points off the curve and the point at infinity, so a
//! [`PublicKey`] always lies in the prime-order group.
//!
//! [`PublicKey::verify`] checks a [`Signature`] read from strict DER
//! ([`Signature::from_der`]) or from the fixed-length `r || s` form
//! ([`Signature::from_bytes`]) against a digest the caller computed.
#![forbid(unsafe_code)]

mod ecdsa;
mod params;
#[cfg(test)]
mod tests;

use core::fmt;

use crate::ct::zeroize::zeroize;
use crate::ec::Curve;
use crate::ec::mul::scalar_mul_affine;
use crate::ec::point::Projective;
use crate::ec::sec1;
use crate::rand::{EntropyError, EntropySource};
use params::P256;

pub use ecdsa::{InvalidSignature, MAX_DER_LEN, Signature};

type Point = Projective<P256, 4>;

/// Length in bytes of a field element or a scalar.
pub const ELEMENT_LEN: usize = 32;

/// Length in bytes of an uncompressed SEC1 point, `0x04 || x || y`.
pub const UNCOMPRESSED_LEN: usize = 1 + 2 * ELEMENT_LEN;

/// The bytes are not a P-256 public key: wrong length or tag, a
/// coordinate of `p` or more, a point off the curve, or the point at
/// infinity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidPublicKey;

impl fmt::Display for InvalidPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid P-256 public key")
    }
}

impl core::error::Error for InvalidPublicKey {}

/// The bytes are not a P-256 private key: the value is zero or not below
/// the group order `n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidSecretKey;

impl fmt::Display for InvalidSecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid P-256 private key")
    }
}

impl core::error::Error for InvalidSecretKey {}

/// A P-256 public key: a point on the curve other than the point at
/// infinity. Public data.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PublicKey {
    // affine coordinates in Montgomery form
    x: [u64; 4],
    y: [u64; 4],
}

impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PublicKey(")?;
        for b in self.to_sec1_uncompressed() {
            write!(f, "{b:02x}")?;
        }
        f.write_str(")")
    }
}

impl PublicKey {
    /// Decodes a SEC1 point (SEC1 v2 §2.3.4): `0x04 || x || y`
    /// ([`UNCOMPRESSED_LEN`] bytes) or `0x02 || x` / `0x03 || x`
    /// (`1 + ELEMENT_LEN` bytes, the tag giving the parity of y).
    ///
    /// # Errors
    ///
    /// [`InvalidPublicKey`] for any other length or tag (the one-byte
    /// encoding `0x00` of the point at infinity included), a coordinate of
    /// `p` or more, a compressed `x` with no point on the curve, and an
    /// uncompressed point that does not satisfy the curve equation.
    pub fn from_sec1(bytes: &[u8]) -> Result<Self, InvalidPublicKey> {
        let p = sec1::decode::<P256, 4>(bytes).ok_or(InvalidPublicKey)?;
        Ok(PublicKey { x: p.x, y: p.y })
    }

    /// Encodes the key as an uncompressed SEC1 point, the form TLS 1.3
    /// key shares use.
    pub fn to_sec1_uncompressed(&self) -> [u8; UNCOMPRESSED_LEN] {
        let mut out = [0u8; UNCOMPRESSED_LEN];
        sec1::encode_uncompressed::<P256, 4>(&self.x, &self.y, &mut out);
        out
    }

    fn point(&self) -> Point {
        Point::from_affine(self.x, self.y)
    }
}

/// A P-256 private key, a scalar in `[1, n - 1]`. Wiped on drop.
pub struct SecretKey {
    // little-endian limbs, not in Montgomery form
    d: [u64; 4],
}

impl fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretKey")
    }
}

impl Drop for SecretKey {
    fn drop(&mut self) {
        zeroize(&mut self.d);
    }
}

impl SecretKey {
    /// Draws a key from `rng` by rejection sampling (FIPS 186-5 A.2.2):
    /// 32 random bytes are taken as a big-endian integer and drawn again
    /// while it is zero or not below `n`, which happens with probability
    /// below `2^-32` per draw.
    ///
    /// # Errors
    ///
    /// [`EntropyError`] when the source fails; nothing is kept from it.
    pub fn generate(rng: &mut impl EntropySource) -> Result<Self, EntropyError> {
        let mut buf = [0u8; ELEMENT_LEN];
        let key = loop {
            if let Err(e) = rng.fill(&mut buf) {
                break Err(e);
            }
            if let Ok(key) = Self::from_bytes(&buf) {
                break Ok(key);
            }
        };
        zeroize(&mut buf);
        key
    }

    /// Reads a big-endian scalar.
    ///
    /// # Errors
    ///
    /// [`InvalidSecretKey`] when the value is zero or `n` or more; it is
    /// not reduced. Only that verdict leaves the constant-time code.
    pub fn from_bytes(bytes: &[u8; ELEMENT_LEN]) -> Result<Self, InvalidSecretKey> {
        let order = &P256::ORDER;
        let (d, in_range) = order.decode_be(bytes);
        let key = SecretKey { d };
        if (in_range & !order.is_zero(&key.d)).reveal() {
            Ok(key)
        } else {
            Err(InvalidSecretKey)
        }
    }

    /// The scalar as 32 big-endian bytes.
    pub fn to_bytes(&self) -> [u8; ELEMENT_LEN] {
        let mut out = [0u8; ELEMENT_LEN];
        P256::ORDER.encode_be(&self.d, &mut out);
        out
    }

    /// The public key, the scalar times the generator.
    pub fn public_key(&self) -> PublicKey {
        // d is in [1, n - 1], so the product is never the point at infinity
        let (x, y) = scalar_mul_affine(&Point::GENERATOR, &self.d);
        PublicKey { x, y }
    }

    /// Diffie-Hellman with a peer's public key: the x-coordinate of
    /// `[d] Q`, 32 big-endian bytes (SEC1 v2 §3.3.1, the TLS 1.3 shared
    /// secret of RFC 8446 §7.4.2). It cannot fail: `Q` lies in the group of
    /// prime order `n` and `d` is in `[1, n - 1]`, so the product is never
    /// the point at infinity.
    pub fn agree(&self, peer: &PublicKey) -> SharedSecret {
        let (mut x, mut y) = scalar_mul_affine(&peer.point(), &self.d);
        let mut plain = P256::FIELD.leave_mont(&x);
        let mut out = [0u8; ELEMENT_LEN];
        P256::FIELD.encode_be(&plain, &mut out);
        for c in [&mut x, &mut y, &mut plain] {
            zeroize(c);
        }
        SharedSecret(out)
    }
}

/// The output of a Diffie-Hellman exchange. Wiped on drop.
pub struct SharedSecret([u8; ELEMENT_LEN]);

impl fmt::Debug for SharedSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SharedSecret")
    }
}

impl Drop for SharedSecret {
    fn drop(&mut self) {
        zeroize(&mut self.0);
    }
}

impl SharedSecret {
    /// The 32 secret bytes, to be fed to a key derivation function.
    pub fn as_bytes(&self) -> &[u8; ELEMENT_LEN] {
        &self.0
    }
}
