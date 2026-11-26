//! What a [`ClientConfig`] offers of TLS 1.2.

use super::{ClientConfig, nonempty_and_distinct};
use crate::cipher_suite::CipherSuite;
use crate::error::Error;
use crate::registry::ProtocolVersion;

/// The oldest version offered and the TLS 1.2 suites; an empty list
/// stands for [`CipherSuite::DEFAULT_TLS12`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Tls12Offer<'a> {
    min_version: ProtocolVersion,
    suites: &'a [CipherSuite],
}

impl<'a> Tls12Offer<'a> {
    pub(super) const NONE: Self = Tls12Offer {
        min_version: ProtocolVersion::Tls13,
        suites: &[],
    };

    /// The TLS 1.2 suites the `ClientHello` offers, or `None` when it
    /// offers TLS 1.3 alone.
    pub(super) const fn suites(&self) -> Option<&'a [CipherSuite]> {
        match self.min_version {
            ProtocolVersion::Tls12 => Some(self.list()),
            ProtocolVersion::Tls13 => None,
        }
    }

    const fn list(&self) -> &'a [CipherSuite] {
        if self.suites.is_empty() {
            CipherSuite::DEFAULT_TLS12
        } else {
            self.suites
        }
    }
}

impl<'a> ClientConfig<'a> {
    /// Offers TLS 1.2 beside TLS 1.3 when `version` is
    /// [`ProtocolVersion::Tls12`]; [`ProtocolVersion::Tls13`], the
    /// default, offers TLS 1.3 alone: its `ClientHello` is the same, byte
    /// for byte, as in a build without the `tls12` feature.
    ///
    /// Offering TLS 1.2 adds the TLS 1.2 suites after the TLS 1.3 ones,
    /// TLS 1.2 to `supported_versions`, and the extensions
    /// `renegotiation_info` (empty, RFC 5746), `extended_master_secret`
    /// (RFC 7627) and `ec_point_formats` (uncompressed only, RFC 8422).
    /// The connection then takes a TLS 1.2 server that sends
    /// `extended_master_secret`, never renegotiates, and resumes no
    /// session.
    ///
    /// ```
    /// use torajs_tls::ProtocolVersion;
    /// use torajs_tls::client::ClientConfig;
    ///
    /// let config = ClientConfig::new().with_min_version(ProtocolVersion::Tls12);
    /// assert_eq!(config.min_version(), ProtocolVersion::Tls12);
    /// assert_eq!(config.tls12_cipher_suites(), torajs_tls::CipherSuite::DEFAULT_TLS12);
    /// ```
    #[must_use]
    pub const fn with_min_version(self, version: ProtocolVersion) -> Self {
        ClientConfig {
            tls12: Tls12Offer {
                min_version: version,
                suites: self.tls12.suites,
            },
            ..self
        }
    }

    /// The oldest version offered: TLS 1.3 unless
    /// [`with_min_version`](Self::with_min_version) set TLS 1.2.
    #[must_use]
    pub const fn min_version(&self) -> ProtocolVersion {
        self.tls12.min_version
    }

    /// Offers `suites` when TLS 1.2 is offered, most preferred first.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when `suites` is empty, names a suite
    /// twice, or names a TLS 1.3 suite.
    pub fn with_tls12_cipher_suites(self, suites: &'a [CipherSuite]) -> Result<Self, Error> {
        let tls12 = suites
            .iter()
            .all(|s| matches!(s.version(), ProtocolVersion::Tls12));
        if !nonempty_and_distinct(suites) || !tls12 {
            return Err(Error::InvalidConfig);
        }
        Ok(ClientConfig {
            tls12: Tls12Offer {
                min_version: self.tls12.min_version,
                suites,
            },
            ..self
        })
    }

    /// The TLS 1.2 suites offered when TLS 1.2 is:
    /// [`CipherSuite::DEFAULT_TLS12`] unless set otherwise.
    #[must_use]
    pub const fn tls12_cipher_suites(&self) -> &'a [CipherSuite] {
        self.tls12.list()
    }
}
