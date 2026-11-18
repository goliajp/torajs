//! The server side of a connection: its configuration, the key it signs
//! with, and [`Connection`], which reads the client's `ClientHello`,
//! answers with a `HelloRetryRequest` or the server's flight, checks the
//! client's certificate when it asked for one and the client's
//! `Finished` (§4.1–§4.4), and carries the connection on after the
//! handshake (§4.6, §5, §6).
//!
//! A [`ServerConfig`] holds one [`Credential`] or more (a certificate
//! chain and the [`SigningKey`] for its end-entity certificate), and
//! what the server accepts; a [`Connection`] draws the random values for
//! one connection from the caller's
//! [`EntropySource`](torajs_crypto::rand::EntropySource) when it is made,
//! and works over two buffers the caller owns, as the client does.
//!
//! ```text
//! ClientHello ─▶ suite, group, credential and scheme, ALPN chosen
//!   ├─ no key share in a usable group ─▶ HelloRetryRequest ─▶ ClientHello again
//!   └─ ServerHello, EncryptedExtensions, [CertificateRequest], Certificate,
//!      CertificateVerify, Finished
//!        ─▶ [client Certificate, CertificateVerify checked]
//!        ─▶ client Finished checked ─▶ application data, KeyUpdate, close_notify
//! ```
//!
//! A connection made with [`Connection::new`] asks for no client
//! certificate; one made with [`Connection::with_client_check`] asks for
//! one during the handshake and checks it as a [`ClientCheck`] (a
//! [`ClientCertVerifier`], a time, whether a certificate is required and
//! the signature schemes requested) says.
//!
//! This release authenticates with a certificate only: it accepts no
//! pre-shared key and no early data, asks for no client certificate
//! after the handshake (§4.6.2), and sends no session ticket.
//!
//! ```
//! use torajs_tls::server::{ServerConfig, SigningKey};
//!
//! // a PKCS #8 key that is not one
//! assert!(SigningKey::from_pkcs8_der(&[0x30, 0x00]).is_err());
//! # let _ = ServerConfig::new;
//! ```

pub(crate) mod client_auth;
mod client_hello;
mod config;
mod connection;
mod credential;
mod key_exchange;
mod messages;
mod negotiate;
mod rng;
mod signing_key;

pub use crate::client::KeyUpdateRequest;
pub use client_auth::{ClientAuth, ClientCertVerifier, ClientCheck, NoClientAuth};
pub use config::ServerConfig;
pub use connection::{Connection, RECOMMENDED_BUFFER_LEN};
pub use credential::Credential;
pub use signing_key::SigningKey;

/// How many code points of the client's `signature_algorithms`
/// [`Connection::peer_signature_algorithms`] keeps.
pub const MAX_PEER_SIGNATURE_ALGORITHMS: usize = 64;
