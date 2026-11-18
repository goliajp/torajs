//! [`ServerConfig`], what a server authenticates with and accepts.

use core::fmt;

use torajs_x509::Cert;

use super::SigningKey;
use crate::cipher_suite::CipherSuite;
use crate::error::Error;
use crate::registry::{NamedGroup, SignatureScheme};

/// Longest `certificate_list` of a `Certificate` message: its three-byte
/// length prefix (§4.4.2).
const MAX_CERTIFICATE_LIST: usize = (1 << 24) - 1;

/// What a server offers: its certificate chain and the key of its
/// end-entity certificate, the cipher suites and groups it accepts and
/// the schemes it signs with in the order it prefers them, and the ALPN
/// protocols it speaks (RFC 7301).
///
/// The default suites are [`CipherSuite::DEFAULT`], the default groups
/// [`NamedGroup::DEFAULT`] and the default signing schemes
/// [`SignatureScheme::DEFAULT`]; no ALPN protocol is configured, so the
/// server answers none. The signature scheme is the first of the signing
/// schemes that the key signs with and the client lists.
///
/// `Debug` prints the key's kind only.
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
    certificate_chain: &'a [&'a [u8]],
    key: &'a SigningKey,
    alpn: &'a [&'a [u8]],
    cipher_suites: &'a [CipherSuite],
    groups: &'a [NamedGroup],
    signing_schemes: &'a [SignatureScheme],
}

impl fmt::Debug for ServerConfig<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerConfig")
            .field("certificates", &self.certificate_chain.len())
            .field("key", self.key)
            .field("alpn", &self.alpn)
            .field("cipher_suites", &self.cipher_suites)
            .field("groups", &self.groups)
            .field("signing_schemes", &self.signing_schemes)
            .finish()
    }
}

impl<'a> ServerConfig<'a> {
    /// A configuration that sends `certificate_chain`, DER certificates
    /// with the end-entity certificate first, and signs with `key`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when the chain is empty, holds an empty
    /// certificate or is longer than a `Certificate` message holds, or
    /// when its end-entity certificate does not parse or carries another
    /// key than `key`.
    pub fn new(certificate_chain: &'a [&'a [u8]], key: &'a SigningKey) -> Result<Self, Error> {
        let leaf = certificate_chain.first().ok_or(Error::InvalidConfig)?;
        let mut total = 0usize;
        for cert in certificate_chain {
            if cert.is_empty() {
                return Err(Error::InvalidConfig);
            }
            // cert_data<1..2^24-1> and an empty extensions<0..2^16-1>
            total = total.saturating_add(3 + cert.len() + 2);
        }
        if total > MAX_CERTIFICATE_LIST {
            return Err(Error::InvalidConfig);
        }
        let leaf = Cert::parse(leaf).map_err(|_| Error::InvalidConfig)?;
        if !key.matches(leaf.spki()) {
            return Err(Error::InvalidConfig);
        }
        Ok(ServerConfig {
            certificate_chain,
            key,
            alpn: &[],
            cipher_suites: CipherSuite::DEFAULT,
            groups: NamedGroup::DEFAULT,
            signing_schemes: SignatureScheme::DEFAULT,
        })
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

    /// The cipher suites the server accepts, most preferred first.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] for an empty list or a suite listed twice.
    pub fn with_cipher_suites(self, suites: &'a [CipherSuite]) -> Result<Self, Error> {
        if !nonempty_and_distinct(suites) {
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

    /// The schemes the server signs its `CertificateVerify` with, most
    /// preferred first. The server takes the first of them that its key
    /// signs with ([`SigningKey::schemes`]) and the client lists in
    /// `signature_algorithms`.
    ///
    /// A scheme the key does not sign with may be listed, so that one list
    /// serves RSA and ECDSA keys alike; the `rsa_pkcs1_*` schemes may be
    /// listed too, but never sign a `CertificateVerify` (§4.4.3). A list
    /// that names no scheme of the key refuses every client with
    /// `handshake_failure` (§4.1.1).
    ///
    /// ```
    /// use torajs_tls::server::ServerConfig;
    /// use torajs_tls::{Error, SignatureScheme};
    ///
    /// /// An RSA deployment that signs with SHA-384 when the client
    /// /// accepts it, and with SHA-256 otherwise.
    /// fn sha384_first(config: ServerConfig<'_>) -> Result<ServerConfig<'_>, Error> {
    ///     config.with_signing_schemes(&[
    ///         SignatureScheme::RsaPssRsaeSha384,
    ///         SignatureScheme::RsaPssRsaeSha256,
    ///     ])
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] for an empty list or a scheme listed
    /// twice.
    pub fn with_signing_schemes(self, schemes: &'a [SignatureScheme]) -> Result<Self, Error> {
        if !nonempty_and_distinct(schemes) {
            return Err(Error::InvalidConfig);
        }
        Ok(ServerConfig {
            signing_schemes: schemes,
            ..self
        })
    }

    /// The certificate chain, end-entity certificate first.
    #[must_use]
    pub const fn certificate_chain(&self) -> &'a [&'a [u8]] {
        self.certificate_chain
    }

    /// The key of the end-entity certificate.
    #[must_use]
    pub const fn key(&self) -> &'a SigningKey {
        self.key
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

    /// The schemes the server signs with, most preferred first.
    #[must_use]
    pub const fn signing_schemes(&self) -> &'a [SignatureScheme] {
        self.signing_schemes
    }
}

pub(super) fn nonempty_and_distinct<T: PartialEq>(items: &[T]) -> bool {
    !items.is_empty()
        && items
            .iter()
            .enumerate()
            .all(|(i, item)| !items[..i].contains(item))
}
