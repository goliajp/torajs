//! [`ClientConfig`], what a client offers in its `ClientHello`.

use super::DnsName;
use crate::cipher_suite::{CipherSuite, all_tls13};
use crate::conn::certificate::DEFAULT_MIN_RSA_BITS;
use crate::error::Error;
use crate::registry::{NamedGroup, SignatureScheme};

#[cfg(feature = "tls12")]
mod tls12;
#[cfg(not(feature = "tls12"))]
#[path = "config/tls12_off.rs"]
mod tls12;

/// What a client offers: the server name, ALPN protocols, cipher suites
/// and signature schemes, and whether to use the middlebox compatibility
/// mode of RFC 8446 §D.4.
///
/// The configuration borrows its lists and is `Copy`. Each setter checks
/// its own input: no empty or repeated list entries, no ALPN name the
/// extension cannot carry. The setters do not bound the size of the whole
/// message, so a long ALPN list can still make
/// [`ClientHello::encode`](super::ClientHello::encode) fail with
/// [`Error::MessageTooLong`] when the extensions outgrow their two-byte
/// length prefix, and
/// [`ClientHello::encode_record`](super::ClientHello::encode_record) fail
/// with it when the message is longer than one record (2^14 bytes).
///
/// ```
/// use torajs_tls::CipherSuite;
/// use torajs_tls::client::{ClientConfig, DnsName};
///
/// const ALPN: &[&[u8]] = &[b"h2", b"http/1.1"];
///
/// let config = ClientConfig::new()
///     .with_server_name(DnsName::new("example.com")?)
///     .with_alpn(ALPN)?
///     .with_cipher_suites(&[CipherSuite::ChaCha20Poly1305Sha256])?;
/// assert_eq!(config.server_name().map(|n| n.as_str()), Some("example.com"));
/// assert!(config.middlebox_compatibility());
/// # Ok::<(), torajs_tls::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClientConfig<'a> {
    server_name: Option<DnsName<'a>>,
    alpn: &'a [&'a [u8]],
    cipher_suites: &'a [CipherSuite],
    groups: &'a [NamedGroup],
    signature_schemes: &'a [SignatureScheme],
    middlebox_compatibility: bool,
    min_rsa_bits: u16,
    /// What is offered of TLS 1.2: nothing, and no bytes, without the
    /// `tls12` feature.
    tls12: tls12::Tls12Offer<'a>,
}

impl Default for ClientConfig<'_> {
    fn default() -> Self {
        ClientConfig::new()
    }
}

impl<'a> ClientConfig<'a> {
    /// No server name, no ALPN, [`CipherSuite::DEFAULT`],
    /// [`NamedGroup::DEFAULT`], [`SignatureScheme::DEFAULT`], the middlebox compatibility mode on,
    /// and an RSA floor of 1024 bits.
    #[must_use]
    pub const fn new() -> Self {
        ClientConfig {
            server_name: None,
            alpn: &[],
            cipher_suites: CipherSuite::DEFAULT,
            groups: NamedGroup::DEFAULT,
            signature_schemes: SignatureScheme::DEFAULT,
            middlebox_compatibility: true,
            min_rsa_bits: DEFAULT_MIN_RSA_BITS,
            tls12: tls12::Tls12Offer::NONE,
        }
    }

    /// Sends `name` in the `server_name` extension (RFC 6066 §3).
    #[must_use]
    pub const fn with_server_name(self, name: DnsName<'a>) -> Self {
        ClientConfig {
            server_name: Some(name),
            ..self
        }
    }

    /// Offers `protocols` in the `application_layer_protocol_negotiation`
    /// extension (RFC 7301), most preferred first. An empty list sends no
    /// extension.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when a protocol name is empty or longer
    /// than 255 bytes, a name appears twice, or the list does not fit in
    /// its two-byte length prefix.
    pub fn with_alpn(self, protocols: &'a [&'a [u8]]) -> Result<Self, Error> {
        let mut total = 0usize;
        for (i, p) in protocols.iter().enumerate() {
            if p.is_empty() || p.len() > 255 || protocols[..i].contains(p) {
                return Err(Error::InvalidConfig);
            }
            total += 1 + p.len();
        }
        if total > usize::from(u16::MAX) {
            return Err(Error::InvalidConfig);
        }
        Ok(ClientConfig {
            alpn: protocols,
            ..self
        })
    }

    /// Offers `suites`, most preferred first: TLS 1.3 suites only.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when `suites` is empty, names a suite
    /// twice, or names a TLS 1.2 suite.
    pub fn with_cipher_suites(self, suites: &'a [CipherSuite]) -> Result<Self, Error> {
        if !nonempty_and_distinct(suites) || !all_tls13(suites) {
            return Err(Error::InvalidConfig);
        }
        Ok(ClientConfig {
            cipher_suites: suites,
            ..self
        })
    }

    /// Offers `groups` in `supported_groups`, most preferred first. The
    /// first `ClientHello` carries one key share, in the first group; a
    /// server that prefers another of the list asks for it with a
    /// `HelloRetryRequest` (§4.1.4).
    ///
    /// ```
    /// use torajs_tls::NamedGroup;
    /// use torajs_tls::client::ClientConfig;
    ///
    /// // NIST curves only, P-384 first
    /// let config = ClientConfig::new()
    ///     .with_groups(&[NamedGroup::Secp384r1, NamedGroup::Secp256r1])?;
    /// assert_eq!(config.groups()[0], NamedGroup::Secp384r1);
    /// # Ok::<(), torajs_tls::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when `groups` is empty or names a group
    /// twice.
    pub fn with_groups(self, groups: &'a [NamedGroup]) -> Result<Self, Error> {
        if !nonempty_and_distinct(groups) {
            return Err(Error::InvalidConfig);
        }
        Ok(ClientConfig { groups, ..self })
    }

    /// Offers `schemes` in `signature_algorithms`, most preferred first.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when `schemes` is empty or names a scheme
    /// twice.
    pub fn with_signature_schemes(self, schemes: &'a [SignatureScheme]) -> Result<Self, Error> {
        if !nonempty_and_distinct(schemes) {
            return Err(Error::InvalidConfig);
        }
        Ok(ClientConfig {
            signature_schemes: schemes,
            ..self
        })
    }

    /// Turns the middlebox compatibility mode (§D.4) on or off. When on,
    /// the `ClientHello` carries a random 32-byte `legacy_session_id`;
    /// when off, an empty one. The mode's other half, the dummy
    /// `change_cipher_spec` record a client sends before its second
    /// flight, is the job of the handshake state machine, not of this
    /// value.
    #[must_use]
    pub const fn with_middlebox_compatibility(self, on: bool) -> Self {
        ClientConfig {
            middlebox_compatibility: on,
            ..self
        }
    }

    /// Refuses a server whose end-entity certificate has an RSA key of
    /// fewer than `bits` bits ([`Error::UnsupportedCertificate`]). A
    /// floor below 1024 is taken as 1024, since `torajs-crypto` does not
    /// verify with smaller keys; the certificates of the chain above the
    /// end entity are the verifier's to judge.
    #[must_use]
    pub const fn with_min_rsa_bits(self, bits: u16) -> Self {
        let min_rsa_bits = if bits < DEFAULT_MIN_RSA_BITS {
            DEFAULT_MIN_RSA_BITS
        } else {
            bits
        };
        ClientConfig {
            min_rsa_bits,
            ..self
        }
    }

    /// The smallest RSA key accepted in the server's end-entity
    /// certificate, in bits.
    #[must_use]
    pub const fn min_rsa_bits(&self) -> u16 {
        self.min_rsa_bits
    }

    /// The name sent in `server_name`, if any.
    #[must_use]
    pub const fn server_name(&self) -> Option<DnsName<'a>> {
        self.server_name
    }

    /// The ALPN protocols offered, most preferred first.
    #[must_use]
    pub const fn alpn(&self) -> &'a [&'a [u8]] {
        self.alpn
    }

    /// The cipher suites offered, most preferred first.
    #[must_use]
    pub const fn cipher_suites(&self) -> &'a [CipherSuite] {
        self.cipher_suites
    }

    /// The key exchange groups offered, most preferred first; the first
    /// has the key share of the first `ClientHello`.
    #[must_use]
    pub const fn groups(&self) -> &'a [NamedGroup] {
        self.groups
    }

    /// The signature schemes offered, most preferred first.
    #[must_use]
    pub const fn signature_schemes(&self) -> &'a [SignatureScheme] {
        self.signature_schemes
    }

    /// Whether the middlebox compatibility mode (§D.4) is on.
    #[must_use]
    pub const fn middlebox_compatibility(&self) -> bool {
        self.middlebox_compatibility
    }
}

impl<'a> ClientConfig<'a> {
    /// The TLS 1.2 suites the `ClientHello` offers, or `None` when it
    /// offers TLS 1.3 alone.
    pub(crate) const fn tls12_offer(&self) -> Option<&'a [CipherSuite]> {
        self.tls12.suites()
    }
}

pub(crate) fn nonempty_and_distinct<T: PartialEq>(items: &[T]) -> bool {
    !items.is_empty()
        && items
            .iter()
            .enumerate()
            .all(|(i, item)| !items[..i].contains(item))
}
