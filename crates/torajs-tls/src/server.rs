//! The server side of a connection: its configuration, the key it signs
//! with, and [`Connection`], which reads the client's `ClientHello`,
//! answers with a `HelloRetryRequest` or the server's flight, checks the
//! client's `Finished` (§4.1–§4.4), and carries the connection on after
//! the handshake (§4.6, §5, §6).
//!
//! A [`ServerConfig`] holds the certificate chain, the [`SigningKey`]
//! for its end-entity certificate, and what the server accepts; a
//! [`Connection`] draws the random values for one connection from the
//! caller's [`EntropySource`](torajs_crypto::rand::EntropySource) when
//! it is made, and works over two buffers the caller owns, as the client
//! does.
//!
//! ```text
//! ClientHello ─▶ suite, group, scheme, ALPN chosen
//!   ├─ no key share in a usable group ─▶ HelloRetryRequest ─▶ ClientHello again
//!   └─ ServerHello, EncryptedExtensions, Certificate, CertificateVerify, Finished
//!        ─▶ client Finished checked ─▶ application data, KeyUpdate, close_notify
//! ```
//!
//! This release authenticates with a certificate only: it accepts no
//! pre-shared key and no early data, asks for no client certificate,
//! and sends no session ticket.
//!
//! ```
//! use torajs_tls::server::{ServerConfig, SigningKey};
//!
//! // a PKCS #8 key that is not one
//! assert!(SigningKey::from_pkcs8_der(&[0x30, 0x00]).is_err());
//! # let _ = ServerConfig::new;
//! ```

mod client_hello;
mod config;
mod connection;
mod key_exchange;
mod messages;
mod negotiate;
mod rng;
mod signing_key;

pub use crate::client::KeyUpdateRequest;
pub use config::ServerConfig;
pub use connection::{Connection, RECOMMENDED_BUFFER_LEN};
pub use signing_key::SigningKey;
