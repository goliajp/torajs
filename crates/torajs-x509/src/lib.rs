//! X.509 building blocks for `no_std` targets.
//!
//! The crate depends only on `torajs-crypto` (for hashing and signature
//! verification), never allocates and never reads a clock: the current
//! time is a [`UnixTime`] value passed in by the caller.
//!
//! # Contents
//!
//! | item | contents |
//! |---|---|
//! | [`der`] | a strict zero-copy DER reader (X.690 §10) |
//! | [`oid`] | the object identifiers the crate recognizes |
//! | [`pkcs8`] | unencrypted P-256, P-384 and RSA private keys in PKCS #8 form (RFC 5958 §2) |
//! | [`Cert`] | an X.509 v3 certificate parsed in place (RFC 5280 §4.1) |
//! | [`ext`] | decoders for basic constraints, key usage and extended key usage |
//! | [`verify_signature`] | ECDSA, RSASSA-PKCS1-v1_5 and RSASSA-PSS verification from a DER `AlgorithmIdentifier` and `SubjectPublicKeyInfo` |
//! | [`ServerName`], [`DnsName`] | the name a client expects, and [`Cert::verify_is_valid_for_name`] to match it (RFC 9525 §6) |
//! | [`NameConstraints`] | the name constraints extension and its check over a certificate's names (RFC 5280 §4.2.1.10) |
//! | [`TrustAnchor`] | a trusted subject name, public key and optional name constraints (RFC 5280 §6.1.1 (d)) |
//! | [`Verifier`] | certification path building and validation for TLS server and client certificates, document-signing certificates and time-stamping certificates, with work limits set by a [`Budget`]; a valid path comes back as a [`VerifiedPath`] |
//! | [`UnixTime`] | seconds since the Unix epoch, parsed from `UTCTime` and `GeneralizedTime` as RFC 5280 §4.1.2.5 profiles them |
//! | [`Error`] | why an input was rejected |
//!
//! # Example
//!
//! ```
//! use torajs_x509::UnixTime;
//! use torajs_x509::der::Reader;
//!
//! // Validity ::= SEQUENCE { notBefore UTCTime, notAfter GeneralizedTime }
//! let mut input = vec![0x30, 0x20, 0x17, 0x0d];
//! input.extend_from_slice(b"490101000000Z");
//! input.extend_from_slice(&[0x18, 0x0f]);
//! input.extend_from_slice(b"20500101000000Z");
//!
//! let (not_before, not_after) = Reader::read_all(&input, |r| {
//!     r.read_sequence(|r| Ok((r.read_time()?, r.read_time()?)))
//! })?;
//! assert_eq!(not_before, UnixTime::from_secs(2_493_072_000));
//! assert_eq!(not_after, UnixTime::from_secs(2_524_608_000));
//! # Ok::<(), torajs_x509::Error>(())
//! ```

#![no_std]
#![forbid(unsafe_code)]

// unit tests read vector files; the shared json reader names `std` paths
#[cfg(test)]
extern crate std;

#[cfg(test)]
mod test_json;

mod anchor;
mod budget;
mod cert;
pub mod der;
mod error;
pub mod ext;
mod name;
pub mod oid;
pub mod pkcs8;
mod signature;
mod spki;
mod time;
mod verify;

pub use anchor::TrustAnchor;
pub use budget::Budget;
pub use cert::Cert;
pub use error::Error;
pub use name::{DnsName, NameConstraints, ServerName};
pub use signature::verify_signature;
pub use time::UnixTime;
pub use verify::{Intermediates, MAX_PATH_INTERMEDIATES, VerifiedPath, Verifier};

// the README's examples compile and run with the crate's doctests
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
