//! The platform's trusted root certificates, as DER.
//!
//! The crate reads no environment and opens no file by itself: on Linux
//! the caller supplies the file system as an [`Fs`] and the values of
//! `SSL_CERT_FILE` / `SSL_CERT_DIR` as arguments; on macOS the Security
//! framework is opened with `dlopen` on first use, so a program that never
//! loads roots does not load the framework either.
//!
//! On macOS the crate resolves exactly twelve Security / CoreFoundation
//! symbols. They are the complete approved exception set for system
//! frameworks; adding one needs a new approval.
//!
//! Certificates come out as DER bytes, deduplicated, in the order first
//! found. Nothing here parses them: a PEM block whose base64 decodes is
//! passed on even if it is not a certificate, and the caller is expected
//! to parse each one (with `torajs-x509`'s `TrustAnchor::from_root_cert_der`,
//! which also leaves out expired and non-CA roots).
//!
//! # Contents
//!
//! | item | contents |
//! |---|---|
//! | [`pem`] | `CERTIFICATE` blocks of a PEM text, decoded one by one |
//! | [`DerSet`] | an insertion-ordered set of DER encodings |
//! | [`Fs`] | the file system operations the Linux probe needs |
//! | [`linux`] | the bundle files and certificate directories Go probes |
//! | [`trust_settings`] | how a macOS trust settings array decides a root |
//! | `darwin` (macOS only) | the roots of the user, admin and system trust domains |
//!
//! # Example
//!
//! ```
//! use torajs_trust_roots::DerSet;
//! use torajs_trust_roots::pem;
//!
//! let text = b"-----BEGIN CERTIFICATE-----\nMAA=\n-----END CERTIFICATE-----\n";
//! let mut roots = DerSet::new();
//! pem::decode(text, &mut |der| {
//!     roots.insert(der);
//! });
//! assert_eq!(roots.iter().collect::<Vec<_>>(), [&[0x30, 0x00][..]]);
//! ```

#![no_std]

extern crate alloc;

#[cfg(test)]
extern crate std;

#[cfg(target_os = "macos")]
pub mod darwin;
mod der_set;
mod fs;
pub mod linux;
pub mod pem;
pub mod trust_settings;

pub use der_set::{DerSet, Iter};
pub use fs::{Fs, FsError};
