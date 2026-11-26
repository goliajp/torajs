//! [`ServerConfig`], what a server authenticates with and accepts.

use core::fmt;
use core::iter;

use super::{Credential, SigningKey};
use crate::cipher_suite::{CipherSuite, all_tls13};
use crate::error::Error;
use crate::registry::NamedGroup;

/// What a server offers: the credentials it authenticates with (a
/// certificate chain, the key of its end-entity certificate and the
/// schemes that key signs with), the cipher suites and groups it accepts,
/// and the ALPN protocols it speaks (RFC 7301).
///
/// The default suites are [`CipherSuite::DEFAULT`] and the default groups
/// [`NamedGroup::DEFAULT`]; no ALPN protocol is configured, so the server
/// answers none.
///
/// `Debug` prints each credential's chain length, key kind and schemes.
///
/// ```
/// use torajs_tls::server::{ServerConfig, SigningKey};
/// use torajs_tls::{CipherSuite, Error};
///
/// /// A configuration for one certificate chain (end-entity certificate
/// /// first) that speaks HTTP/2 and HTTP/1.1 and prefers ChaCha20-Poly1305.
/// fn config<'a>(chain: &'a [&'a [u8]], key: &'a SigningKey) -> Result<ServerConfig<'a>, Error> {
///     ServerConfig::new(chain, key)?
///         .with_alpn(&[b"h2", b"http/1.1"])?
///         .with_cipher_suites(&[CipherSuite::ChaCha20Poly1305Sha256, CipherSuite::Aes128GcmSha256])
/// }
/// ```
#[derive(Clone, Copy)]
pub struct ServerConfig<'a> {
    first: Credential<'a>,
    rest: &'a [Credential<'a>],
    alpn: &'a [&'a [u8]],
    cipher_suites: &'a [CipherSuite],
    groups: &'a [NamedGroup],
}

impl fmt::Debug for ServerConfig<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        struct Credentials<'r, 'a>(&'r ServerConfig<'a>);
        impl fmt::Debug for Credentials<'_, '_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_list().entries(self.0.credentials()).finish()
            }
        }
        f.debug_struct("ServerConfig")
            .field("credentials", &Credentials(self))
            .field("alpn", &self.alpn)
            .field("cipher_suites", &self.cipher_suites)
            .field("groups", &self.groups)
            .finish()
    }
}

impl<'a> ServerConfig<'a> {
    /// A configuration with one credential, which sends
    /// `certificate_chain`, DER certificates with the end-entity
    /// certificate first, and signs with `key`: the same as
    /// [`from_credentials`](Self::from_credentials) with
    /// [`Credential::new`]`(certificate_chain, key)` alone.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when [`Credential::new`] refuses the chain
    /// and key.
    pub fn new(certificate_chain: &'a [&'a [u8]], key: &'a SigningKey) -> Result<Self, Error> {
        Ok(Self::with_first(
            Credential::new(certificate_chain, key)?,
            &[],
        ))
    }

    /// A configuration with several credentials, the most preferred
    /// first. In this release the server authenticates with the first of
    /// them that has a signing scheme the client lists in
    /// `signature_algorithms`, and refuses a client for which none has
    /// one with `handshake_failure` (§4.1.1); other parts of the
    /// `ClientHello`, such as `server_name`, may take part in the choice
    /// in later releases. [`Connection::credential_index`] tells which
    /// credential was chosen.
    ///
    /// The same credential may be listed twice; the second is then never
    /// chosen.
    ///
    /// [`Connection::credential_index`]: super::Connection::credential_index
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::server::{Credential, ServerConfig};
    ///
    /// /// An ECDSA credential for the clients that take it, and an RSA one
    /// /// for the others.
    /// fn dual<'a>(both: &'a [Credential<'a>; 2]) -> Result<ServerConfig<'a>, Error> {
    ///     ServerConfig::from_credentials(both)?.with_alpn(&[b"h2"])
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] for an empty list.
    pub fn from_credentials(credentials: &'a [Credential<'a>]) -> Result<Self, Error> {
        let (first, rest) = credentials.split_first().ok_or(Error::InvalidConfig)?;
        Ok(Self::with_first(*first, rest))
    }

    const fn with_first(first: Credential<'a>, rest: &'a [Credential<'a>]) -> Self {
        ServerConfig {
            first,
            rest,
            alpn: &[],
            cipher_suites: CipherSuite::DEFAULT,
            groups: NamedGroup::DEFAULT,
        }
    }

    /// The ALPN protocols the server speaks, most preferred first. A
    /// client that offers ALPN gets the first of them it lists, and one
    /// that lists none of them is refused with `no_application_protocol`
    /// (RFC 7301 §3.2); a client that does not offer ALPN gets none.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] for an empty protocol name, one longer
    /// than 255 bytes, or one listed twice.
    pub fn with_alpn(self, protocols: &'a [&'a [u8]]) -> Result<Self, Error> {
        for (i, p) in protocols.iter().enumerate() {
            if p.is_empty() || p.len() > 255 || protocols[..i].contains(p) {
                return Err(Error::InvalidConfig);
            }
        }
        Ok(ServerConfig {
            alpn: protocols,
            ..self
        })
    }

    /// The cipher suites the server accepts, most preferred first: TLS
    /// 1.3 suites only, since the server speaks TLS 1.3 alone.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] for an empty list, a suite listed twice,
    /// or a TLS 1.2 suite.
    pub fn with_cipher_suites(self, suites: &'a [CipherSuite]) -> Result<Self, Error> {
        if !nonempty_and_distinct(suites) || !all_tls13(suites) {
            return Err(Error::InvalidConfig);
        }
        Ok(ServerConfig {
            cipher_suites: suites,
            ..self
        })
    }

    /// The key exchange groups the server accepts, most preferred first.
    /// The server takes the first of them for which the client sent a key
    /// share; when the client sent none for any of them, it asks for one
    /// in the first of them the client supports, with a
    /// `HelloRetryRequest` (§4.1.4).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] for an empty list or a group listed twice.
    pub fn with_groups(self, groups: &'a [NamedGroup]) -> Result<Self, Error> {
        if !nonempty_and_distinct(groups) {
            return Err(Error::InvalidConfig);
        }
        Ok(ServerConfig { groups, ..self })
    }

    /// The credentials, in the order they were given.
    pub fn credentials(&self) -> impl Iterator<Item = &Credential<'a>> + '_ {
        iter::once(&self.first).chain(self.rest)
    }

    /// The ALPN protocols, most preferred first.
    #[must_use]
    pub const fn alpn(&self) -> &'a [&'a [u8]] {
        self.alpn
    }

    /// The cipher suites, most preferred first.
    #[must_use]
    pub const fn cipher_suites(&self) -> &'a [CipherSuite] {
        self.cipher_suites
    }

    /// The key exchange groups, most preferred first.
    #[must_use]
    pub const fn groups(&self) -> &'a [NamedGroup] {
        self.groups
    }
}

pub(super) fn nonempty_and_distinct<T: PartialEq>(items: &[T]) -> bool {
    !items.is_empty()
        && items
            .iter()
            .enumerate()
            .all(|(i, item)| !items[..i].contains(item))
}
