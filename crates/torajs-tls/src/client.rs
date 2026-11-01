//! The client side of the handshake: its configuration and its
//! `ClientHello` (§4.1.2).
//!
//! A [`ClientConfig`] says what the client offers; a [`ClientHello`]
//! draws the random values for one connection from the caller's
//! [`EntropySource`](torajs_crypto::rand::EntropySource) and writes the
//! message into the caller's buffer.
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
mod name;

pub use config::ClientConfig;
pub use hello::ClientHello;
pub use name::DnsName;
