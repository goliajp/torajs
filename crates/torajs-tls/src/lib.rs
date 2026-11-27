//! TLS 1.3 (RFC 8446) for `no_std` targets, without I/O; with the `tls12`
//! feature, a TLS 1.2 (RFC 5246) client as well.
//!
//! The crate reads and writes bytes in buffers the caller owns; it never
//! opens a socket, reads a clock, draws random numbers or detects CPU
//! features on its own, and never allocates. The cryptographic
//! primitives come from `torajs-crypto` and certificates are read and
//! verified with `torajs-x509`; which hardware instructions they may use
//! is the [`CpuFeatures`](torajs_crypto::cpu::CpuFeatures) value the
//! caller passes in.
//!
//! This release holds the client's side of a connection,
//! [`client::Connection`], the server's side, [`server::Connection`],
//! and the layers they are built from:
//!
//! | item | contents |
//! |---|---|
//! | [`codec`] | `uint8` / `uint16` / `uint24` and length-prefixed vectors of the presentation language (§3), read with [`codec::Reader`] and written with [`codec::Writer`], and [`codec::split_handshake_message`] |
//! | [`record`] | record headers and length limits (§5.1, §5.2), and [`record::RecordCipher`], which protects and opens records in place under one traffic key (§5.2–§5.4) |
//! | [`key_schedule`] | the key schedule: early, handshake and master secrets, traffic secrets and their keys and IVs for a [`key_schedule::Suite`] of the same hash, `Finished` keys and the `KeyUpdate` generation step (§4.4.4, §7.1–§7.3), over SHA-256 or SHA-384, and the running [`key_schedule::Transcript`] hash (§4.4.1) |
//! | [`client`] | what a client offers ([`client::ClientConfig`], [`client::DnsName`]), its [`client::ClientHello`] (§4.1.2), the server's reply ([`client::ServerHelloMessage`]: a [`client::ServerHello`] or a [`client::HelloRetryRequest`], §4.1.3, §4.1.4), the second `ClientHello`, the (EC)DHE [`client::SharedSecret`] in X25519, P-256 or P-384, and [`client::ServerFlight`], which reads and checks the server's encrypted flight (§4.3, §4.4) as a [`client::ServerCheck`] (a [`client::ServerCertVerifier`], a name and a time) says, and writes the client's `Finished`, leaving the client [`client::Established`]; and [`client::Connection`], which drives all of it over two caller buffers (the receive buffer best of [`client::RECOMMENDED_BUFFER_LEN`] bytes) and carries application data, `KeyUpdate` and `close_notify` (§4.6, §5, §6) |
//! | [`server`] | what a server signs with ([`server::SigningKey`], from PKCS #8) and accepts ([`server::ServerConfig`]), how it authenticates a client by its certificate ([`server::ClientCheck`]: a [`server::ClientCertVerifier`], a time, the required or the optional mode and the signature schemes, §4.3.2, §4.4.2), and [`server::Connection`], which reads the `ClientHello`, answers with a `HelloRetryRequest` or the server's flight, checks the client's `Certificate` and `CertificateVerify` when it asked for them and the client's `Finished`, and carries the connection on, over two caller buffers of [`server::RECOMMENDED_BUFFER_LEN`] bytes |
//! | [`CipherSuite`], [`NamedGroup`], [`SignatureScheme`], [`ProtocolVersion`] | the cipher suites (§B.4), key exchange groups (§4.2.7), signature schemes (§4.2.3) and protocol versions this crate implements, and their code points |
//! | [`Alert`], [`AlertDescription`], [`AlertLevel`], [`UnknownDescription`], [`UnknownLevel`] | alert messages (§6) |
//! | [`Error`] | why an operation failed, and with [`Error::alert`] the alert to send for it |
//! | [`Rejection`] | why a certificate verifier refuses the peer's chain: an X.509 error, or an alert the verifier names |
//! | [`MIN_BUFFER_LEN`] | the size of a buffer that holds any record a peer may send |
//! | [`torajs_crypto`] | the cryptography crate whose types this crate's API takes ([`torajs_crypto::cpu::CpuFeatures`], [`torajs_crypto::rand::EntropySource`], the hashes behind [`key_schedule::HashAlgorithm`]), re-exported so that callers use the same version |
//! | [`torajs_x509`] | the certificate crate whose types this crate's API takes ([`torajs_x509::ServerName`], [`torajs_x509::UnixTime`], [`torajs_x509::Cert`], [`torajs_x509::Error`]), re-exported so that callers use the same version |
//!
//! With the `tls12` feature, off by default, a client configured with
//! [`ClientConfig::with_min_version`](client::ClientConfig) offers TLS 1.2
//! too: ECDHE with ECDSA or RSA signatures, AES-GCM or ChaCha20-Poly1305,
//! the extended master secret required (RFC 7627), no renegotiation and
//! no session resumption. Without the feature no TLS 1.2 code is built.
//!
//! # Example
//!
//! ```
//! use torajs_tls::Error;
//! use torajs_tls::codec::Reader;
//! use torajs_tls::record::{ContentType, RecordHeader};
//!
//! // the start of a ClientHello record
//! let bytes = [0x16, 0x03, 0x01, 0x00, 0x04, 0x01, 0x00, 0x00, 0x00];
//! let header = RecordHeader::parse(bytes.first_chunk().ok_or(Error::DecodeError)?)?;
//! header.check_plaintext()?;
//! assert_eq!(header.content_type(), ContentType::Handshake);
//!
//! let mut r = Reader::new(&bytes[5..header.record_len()]);
//! assert_eq!(r.read_u8()?, 1); // client_hello
//! assert_eq!(r.read_u24_prefixed()?, b"");
//! r.finish()?;
//! # Ok::<(), torajs_tls::Error>(())
//! ```

#![no_std]
#![forbid(unsafe_code)]

mod alert;
mod cipher_suite;
pub mod client;
pub mod codec;
mod conn;
mod error;
pub mod key_schedule;
pub mod record;
mod registry;
mod rejection;
pub mod server;
#[cfg(feature = "tls12")]
mod tls12;

pub use alert::{Alert, AlertDescription, AlertLevel, UnknownDescription, UnknownLevel};
pub use cipher_suite::CipherSuite;
pub use error::Error;
pub use record::MIN_BUFFER_LEN;
pub use registry::{NamedGroup, ProtocolVersion, SignatureScheme};
pub use rejection::Rejection;
#[doc(inline)]
pub use server::{Credential, SigningKey};
pub use torajs_crypto;
pub use torajs_x509;

// the README's examples compile and run with the crate's doctests
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
