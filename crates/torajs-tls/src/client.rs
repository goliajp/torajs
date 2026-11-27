//! The client side of a connection: its configuration, its
//! `ClientHello` (§4.1.2), the server's reply (§4.1.3, §4.1.4), the
//! server's encrypted flight up to the client's `Finished` (§4.3, §4.4),
//! and [`Connection`], which drives them over two buffers and carries the
//! connection on after the handshake (§4.6, §5, §6).
//!
//! A [`ClientConfig`] says what the client offers; a [`ClientHello`]
//! draws the random values for one connection from the caller's
//! [`EntropySource`](torajs_crypto::rand::EntropySource) and writes the
//! message into the caller's buffer. [`ServerHelloMessage::parse`] reads
//! the reply. A [`HelloRetryRequest`] goes to [`ClientHello::retry`],
//! which checks it and writes the second `ClientHello`; a
//! [`ServerHello`] goes to [`ClientHello::agree`], which checks it and
//! computes the [`SharedSecret`] the key schedule starts from:
//!
//! ```text
//! ClientHello::new ─▶ encode ─▶ ServerHelloMessage::parse
//!                                 ├─ HelloRetryRequest ─▶ retry ─▶ parse again
//!                                 └─ ServerHello ─▶ ServerFlight::new (agree)
//!                                      ─▶ read × 4 or 5 ─▶ finish ─▶ Established
//! ```
//!
//! [`ServerFlight`] reads the server's encrypted messages in order,
//! checks the certificate chain as the [`ServerCheck`] it is made with
//! says (a [`ServerCertVerifier`], a name and a time), the
//! `CertificateVerify` signature and the `Finished`, and writes the
//! client's `Finished`.
//!
//! ```
//! use torajs_crypto::rand::{EntropyError, EntropySource};
//! use torajs_tls::client::{ClientConfig, ClientHello, DnsName};
//!
//! # struct Os;
//! # impl EntropySource for Os {
//! #     fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
//! #         buf.fill(7);
//! #         Ok(())
//! #     }
//! # }
//! let config = ClientConfig::new().with_server_name(DnsName::new("example.com")?);
//! let hello = ClientHello::new(config, &mut Os)?;
//! let mut message = [0u8; 512];
//! let len = hello.encode(&mut message)?;
//! assert_eq!(message[..4], [1, 0, 0, (len - 4) as u8]);
//! # Ok::<(), torajs_tls::Error>(())
//! ```

pub(crate) mod cert_verify;
pub(crate) mod certificate;
mod config;
mod connection;
pub(crate) mod credential;
pub(crate) mod encrypted_extensions;
pub(crate) mod flight;
mod hello;
pub(crate) mod key_share;
mod name;
pub(crate) mod post_handshake;
pub(crate) mod server_hello;
mod verifier;

pub use crate::conn::certificate::MAX_INTERMEDIATES;
pub use config::ClientConfig;
pub use connection::{Connection, KeyUpdateRequest, RECOMMENDED_BUFFER_LEN};
pub use flight::{Established, Progress, ServerFlight};
pub use hello::ClientHello;
pub use key_share::SharedSecret;
pub use name::DnsName;
pub(crate) use name::MAX_NAME_LEN;
pub use server_hello::{HelloRetryRequest, KeyShare, ServerHello, ServerHelloMessage};
pub use verifier::{ServerCertVerifier, ServerCheck};

/// Length of `Random` and of the compatibility `legacy_session_id`.
pub(crate) const RANDOM_LEN: usize = 32;

/// `legacy_version` of the hello messages (§4.1.2, §4.1.3) and of every
/// record but the one carrying an initial `ClientHello`.
pub(crate) const TLS12: u16 = 0x0303;
/// The version in `supported_versions` (§4.2.1).
pub(crate) const TLS13: u16 = 0x0304;

/// The `record_size_limit` the client sends, and the most it takes from a
/// server: 2^14 + 1, the longest `TLSInnerPlaintext` of TLS 1.3 (§5.4,
/// RFC 8449 §4). The client receives records of any size the protocol
/// allows.
pub(crate) const MAX_RECORD_SIZE_LIMIT: u16 = (1 << 14) + 1;

/// Extension types (§4.2).
pub(crate) mod ext {
    pub(crate) const SERVER_NAME: u16 = 0;
    pub(crate) const SUPPORTED_GROUPS: u16 = 10;
    pub(crate) const SIGNATURE_ALGORITHMS: u16 = 13;
    pub(crate) const ALPN: u16 = 16;
    pub(crate) const RECORD_SIZE_LIMIT: u16 = 28;
    pub(crate) const SUPPORTED_VERSIONS: u16 = 43;
    pub(crate) const CERTIFICATE_AUTHORITIES: u16 = 47;
    pub(crate) const COOKIE: u16 = 44;
    pub(crate) const PRE_SHARED_KEY: u16 = 41;
    pub(crate) const EARLY_DATA: u16 = 42;
    pub(crate) const PSK_KEY_EXCHANGE_MODES: u16 = 45;
    pub(crate) const KEY_SHARE: u16 = 51;
    /// `ec_point_formats` (RFC 8422 §5.1.2), sent when TLS 1.2 is offered.
    pub(crate) const EC_POINT_FORMATS: u16 = 11;
    /// `extended_master_secret` (RFC 7627 §5.1).
    pub(crate) const EXTENDED_MASTER_SECRET: u16 = 23;
    /// `renegotiation_info` (RFC 5746 §3.2).
    pub(crate) const RENEGOTIATION_INFO: u16 = 0xff01;
}
