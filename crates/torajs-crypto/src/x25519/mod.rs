//! X25519 Diffie-Hellman (RFC 7748).
//!
//! ```
//! use torajs_crypto::rand::{EntropyError, EntropySource};
//! use torajs_crypto::x25519::SecretKey;
//!
//! # fn main() -> Result<(), Box<dyn core::error::Error>> {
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
//! let alice = SecretKey::generate(&mut rng)?;
//! let bob = SecretKey::generate(&mut rng)?;
//! let k1 = alice.agree(&bob.public_key())?;
//! let k2 = bob.agree(&alice.public_key())?;
//! assert_eq!(k1.as_bytes(), k2.as_bytes());
//! # Ok(())
//! # }
//! ```
//!
//! The scalar multiplication is a Montgomery ladder of 255 steps with one
//! constant-time conditional swap per step; the scalar never decides a
//! branch or an index. Peer public keys are decoded as RFC 7748 §5 says:
//! the top bit is ignored and values of p or more are reduced. A peer key
//! of low order gives an all-zero shared secret, which [`x25519`] and
//! [`SecretKey::agree`] reject with [`LowOrderPoint`] (RFC 7748 §6.1).
#![forbid(unsafe_code)]

mod field;
mod public;
#[cfg(test)]
mod tests;

use core::fmt;

use crate::ct::zeroize::zeroize;
use crate::ct::{Choice, ct_eq};
use crate::rand::{EntropyError, EntropySource};
use field::Fe;
pub use public::PublicKey;

/// Length in bytes of scalars, u-coordinates and shared secrets.
pub const KEY_LEN: usize = 32;

/// The u-coordinate of the base point, 9.
const BASE_POINT: [u8; KEY_LEN] = {
    let mut b = [0u8; KEY_LEN];
    b[0] = 9;
    b
};

/// (A - 2) / 4 for the curve constant A = 486662.
const A24: u32 = 121_665;

/// The peer's public key is a point of low order, so the shared secret
/// would be all zeros.
///
/// ```
/// use torajs_crypto::x25519::{LowOrderPoint, x25519};
///
/// // u = 0 is a point of low order
/// assert_eq!(x25519(&[1; 32], &[0; 32]), Err(LowOrderPoint));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LowOrderPoint;

impl fmt::Display for LowOrderPoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("X25519 public key is a low-order point")
    }
}

impl core::error::Error for LowOrderPoint {}

/// An X25519 private key. Wiped on drop; a clone holds its own copy,
/// wiped when that copy drops.
///
/// See the [module documentation](crate::x25519) for an example.
#[derive(Clone)]
pub struct SecretKey([u8; KEY_LEN]);

impl fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretKey")
    }
}

impl Drop for SecretKey {
    fn drop(&mut self) {
        zeroize(&mut self.0);
    }
}

impl SecretKey {
    /// Draws a new key from `rng`.
    ///
    /// # Errors
    ///
    /// [`EntropyError`] when the source fails; nothing is kept from it.
    pub fn generate(rng: &mut impl EntropySource) -> Result<Self, EntropyError> {
        let mut key = SecretKey([0; KEY_LEN]);
        rng.fill(&mut key.0)?;
        Ok(key)
    }

    /// Wraps 32 bytes as a key. Any value is accepted: the bits RFC 7748
    /// clamps are fixed when the key is used, not here.
    ///
    /// ```
    /// use torajs_crypto::x25519::{SecretKey, x25519};
    ///
    /// let bytes = [0x2a; 32];
    /// let key = SecretKey::from_bytes(bytes);
    /// let base = {
    ///     let mut u = [0u8; 32];
    ///     u[0] = 9;
    ///     u
    /// };
    /// assert_eq!(key.public_key().as_bytes(), &x25519(&bytes, &base)?);
    /// # Ok::<(), torajs_crypto::x25519::LowOrderPoint>(())
    /// ```
    #[must_use]
    pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        SecretKey(bytes)
    }

    /// Returns the public key, the key times the base point.
    #[must_use]
    pub fn public_key(&self) -> PublicKey {
        PublicKey::from_bytes(ladder(&self.0, &BASE_POINT))
    }

    /// Computes the shared secret with a peer's public key.
    ///
    /// # Errors
    ///
    /// [`LowOrderPoint`] when `peer` has low order and the result would be
    /// all zeros.
    pub fn agree(&self, peer: &PublicKey) -> Result<SharedSecret, LowOrderPoint> {
        x25519(&self.0, peer.as_bytes()).map(SharedSecret)
    }
}

impl From<[u8; KEY_LEN]> for SecretKey {
    fn from(bytes: [u8; KEY_LEN]) -> Self {
        Self::from_bytes(bytes)
    }
}

/// The output of a Diffie-Hellman exchange. Wiped on drop; a clone holds
/// its own copy, wiped when that copy drops.
///
/// See the [module documentation](crate::x25519) for an example.
#[derive(Clone)]
pub struct SharedSecret([u8; KEY_LEN]);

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
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }
}

impl AsRef<[u8]> for SharedSecret {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// The X25519 function of RFC 7748 §5: `scalar` (clamped here) times the
/// point with u-coordinate `u`.
///
/// # Errors
///
/// [`LowOrderPoint`] when the result is all zeros, which happens exactly
/// when `u` is a point of low order. The check runs in constant time.
///
/// ```
/// use torajs_crypto::x25519::x25519;
///
/// # fn unhex(s: &str) -> Result<[u8; 32], Box<dyn core::error::Error>> {
/// #     let v = (0..s.len())
/// #         .step_by(2)
/// #         .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
/// #         .collect::<Result<Vec<u8>, _>>()?;
/// #     Ok(v.as_slice().try_into()?)
/// # }
/// # fn main() -> Result<(), Box<dyn core::error::Error>> {
/// // RFC 7748 §5.2, first test vector
/// let scalar = unhex("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4")?;
/// let u = unhex("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c")?;
/// let out = x25519(&scalar, &u)?;
/// assert_eq!(
///     out,
///     unhex("c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552")?,
/// );
/// # Ok(())
/// # }
/// ```
pub fn x25519(scalar: &[u8; KEY_LEN], u: &[u8; KEY_LEN]) -> Result<[u8; KEY_LEN], LowOrderPoint> {
    let mut out = ladder(scalar, u);
    if ct_eq(&out, &[0; KEY_LEN]).reveal() {
        zeroize(&mut out);
        return Err(LowOrderPoint);
    }
    Ok(out)
}

/// Loads the clamped scalar as four little-endian words, shifted left by
/// one so the top word's top bit is scalar bit 254, the first bit the
/// ladder consumes (bit 255 is cleared by clamping).
fn clamped_words(scalar: &[u8; KEY_LEN]) -> [u64; 4] {
    let mut k = *scalar;
    k[0] &= 248;
    k[31] &= 127;
    k[31] |= 64;
    let mut w = [0u64; 4];
    for (word, chunk) in w.iter_mut().zip(k.as_chunks::<8>().0) {
        *word = u64::from_le_bytes(*chunk);
    }
    zeroize(&mut k);
    [
        (w[3] << 1) | (w[2] >> 63),
        (w[2] << 1) | (w[1] >> 63),
        (w[1] << 1) | (w[0] >> 63),
        w[0] << 1,
    ]
}

/// The Montgomery ladder of RFC 7748 §5, without the low-order check.
fn ladder(scalar: &[u8; KEY_LEN], u: &[u8; KEY_LEN]) -> [u8; KEY_LEN] {
    // most significant word first; each step takes the top bit of k[0]
    // and shifts the whole 256-bit value left by one
    let mut k = clamped_words(scalar);
    let x1 = Fe::from_bytes(u);
    let (mut x2, mut z2) = (Fe::ONE, Fe::ZERO);
    let (mut x3, mut z3) = (x1, Fe::ONE);
    let mut swap = 0u8;
    for _ in 0..255 {
        let bit = (k[0] >> 63) as u8;
        k = [
            (k[0] << 1) | (k[1] >> 63),
            (k[1] << 1) | (k[2] >> 63),
            (k[2] << 1) | (k[3] >> 63),
            k[3] << 1,
        ];
        swap ^= bit;
        let c = Choice::from_bit(swap);
        Fe::cswap(c, &mut x2, &mut x3);
        Fe::cswap(c, &mut z2, &mut z3);
        swap = bit;

        let a = x2.add(z2);
        let aa = a.square();
        let b = x2.sub(z2);
        let bb = b.square();
        let e = aa.sub(bb);
        let c = x3.add(z3);
        let d = x3.sub(z3);
        let da = d.mul(a);
        let cb = c.mul(b);
        x3 = da.add(cb).square();
        z3 = x1.mul(da.sub(cb).square());
        x2 = aa.mul(bb);
        z2 = e.mul(aa.add(e.mul_small(A24)));
    }
    let c = Choice::from_bit(swap);
    Fe::cswap(c, &mut x2, &mut x3);
    Fe::cswap(c, &mut z2, &mut z3);
    let out = x2.mul(z2.invert()).to_bytes();
    zeroize(&mut k);
    for fe in [&mut x2, &mut z2, &mut x3, &mut z3] {
        zeroize(&mut fe.0);
    }
    out
}
