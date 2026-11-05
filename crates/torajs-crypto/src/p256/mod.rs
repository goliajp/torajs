//! Elliptic-curve Diffie-Hellman (SEC1 v2 §3.3.1, NIST SP 800-56A) and
//! ECDSA signing and verification (FIPS 186-5 §6.4) on P-256 (secp256r1).
//!
//! ```
//! use torajs_crypto::p256::{PublicKey, SecretKey};
//! use torajs_crypto::rand::{EntropyError, EntropySource};
//! use torajs_crypto::sha2::sha256;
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
//! // public keys travel as SEC1 bytes
//! let to_bob = alice.public_key().to_sec1_uncompressed();
//! let to_alice = bob.public_key().to_sec1_uncompressed();
//! let k1 = alice.agree(&PublicKey::from_sec1(&to_alice)?);
//! let k2 = bob.agree(&PublicKey::from_sec1(&to_bob)?);
//! assert_eq!(k1.as_bytes(), k2.as_bytes());
//!
//! // ECDSA over a SHA-256 digest
//! let digest = sha256(b"message");
//! let sig = alice.sign(&digest, &mut rng)?;
//! assert!(alice.public_key().verify(&digest, &sig).is_ok());
//! # Ok(())
//! # }
//! ```
//!
//! Points are added with complete projective formulas, so no input takes a
//! special-case path. Multiples of the generator (key generation and
//! signing) use a comb over a precomputed table of 352 affine points
//! (22 KiB) with 6-bit signed windows; other points use 5-bit signed
//! windows over a 16-entry table built per call. Every lookup reads its
//! whole table through masked selects; the secret scalar never decides a
//! branch or an index. Public keys are checked when decoded:
//! [`PublicKey::from_sec1`] rejects coordinates of `p` or more, points off
//! the curve and the point at infinity, so a [`PublicKey`] always lies in
//! the prime-order group.
//!
//! [`PublicKey::verify`] checks a [`Signature`] read from strict DER
//! ([`Signature::from_der`]) or from the fixed-length `r || s` form
//! ([`Signature::from_bytes`]) against a digest the caller computed.
//! [`SecretKey::sign`] makes one with an RFC 6979 nonce over HMAC-SHA-256,
//! hedged with 32 bytes from the caller's entropy source.
#![forbid(unsafe_code)]

mod ecdsa;
mod inv;
#[cfg(test)]
mod inv_tests;
mod params;
#[cfg(test)]
mod sign_tests;
mod table_data;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;

use params::P256;

pub use ecdsa::{InvalidSignature, MAX_DER_LEN, Signature};

crate::ec::keys::curve_keys!(P256, 4, 32, "P-256", "p256");
