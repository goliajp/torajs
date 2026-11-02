//! The client side of the handshake: its configuration, its
//! `ClientHello` (§4.1.2), and the server's reply (§4.1.3, §4.1.4).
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
//!                                 └─ ServerHello ─▶ agree ─▶ SharedSecret
//!                                      ─▶ EarlySecret::into_handshake_secret
//! ```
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

mod config;
mod hello;
mod key_share;
mod name;
mod server_hello;

pub use config::ClientConfig;
pub use hello::ClientHello;
pub use key_share::SharedSecret;
pub use name::DnsName;
pub use server_hello::{HelloRetryRequest, KeyShare, ServerHello, ServerHelloMessage};

/// Length of `Random` and of the compatibility `legacy_session_id`.
const RANDOM_LEN: usize = 32;

/// `legacy_version` of the hello messages (§4.1.2, §4.1.3) and of every
/// record but the one carrying an initial `ClientHello`.
const TLS12: u16 = 0x0303;
/// The version in `supported_versions` (§4.2.1).
const TLS13: u16 = 0x0304;

/// Extension types (§4.2).
mod ext {
    pub(super) const SERVER_NAME: u16 = 0;
    pub(super) const SUPPORTED_GROUPS: u16 = 10;
    pub(super) const SIGNATURE_ALGORITHMS: u16 = 13;
    pub(super) const ALPN: u16 = 16;
    pub(super) const SUPPORTED_VERSIONS: u16 = 43;
    pub(super) const COOKIE: u16 = 44;
    pub(super) const KEY_SHARE: u16 = 51;
}
