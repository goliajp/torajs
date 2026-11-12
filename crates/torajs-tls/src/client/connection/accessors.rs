//! What a [`Connection`] tells about itself: its progress, what the
//! server chose, and keying material exported from it.

use super::Connection;
use super::state::{Closing, State};
use crate::cipher_suite::CipherSuite;
use crate::client::ServerCertVerifier;
use crate::error::Error;
use crate::registry::{NamedGroup, SignatureScheme};

impl<'c, V: ServerCertVerifier> Connection<'c, '_, V> {
    /// Whether the handshake is still going on.
    #[must_use]
    pub const fn is_handshaking(&self) -> bool {
        self.state.is_handshaking()
    }

    /// Whether the server sent `close_notify`: no more application data
    /// will come.
    #[must_use]
    pub const fn peer_closed(&self) -> bool {
        self.link.peer_closed
    }

    /// Whether [`close`](Self::close) was called.
    #[must_use]
    pub const fn is_closing(&self) -> bool {
        !matches!(self.link.closing, Closing::Open)
    }

    /// The error that ended the connection, if any.
    #[must_use]
    pub const fn error(&self) -> Option<Error> {
        match self.state {
            State::Failed(error) => Some(error),
            _ => None,
        }
    }

    /// The cipher suite the server chose, once its `ServerHello` arrived.
    #[must_use]
    pub const fn cipher_suite(&self) -> Option<CipherSuite> {
        self.link.suite
    }

    /// The group of the key exchange (the group of the server's key
    /// share), once its `ServerHello` arrived.
    ///
    /// ```
    /// use torajs_tls::client::{Connection, ServerCertVerifier};
    ///
    /// /// One line on what the handshake settled, for a log.
    /// fn summary<V: ServerCertVerifier>(conn: &Connection<'_, '_, V>) -> String {
    ///     let group = conn.key_exchange_group().map(|g| g.to_string());
    ///     let scheme = conn.peer_signature_scheme().map(|s| s.to_string());
    ///     format!(
    ///         "group={} retried={} signed_with={} record_limit={:?}",
    ///         group.as_deref().unwrap_or("-"),
    ///         conn.hello_retried(),
    ///         scheme.as_deref().unwrap_or("-"),
    ///         conn.peer_record_size_limit(),
    ///     )
    /// }
    /// ```
    #[must_use]
    pub const fn key_exchange_group(&self) -> Option<NamedGroup> {
        self.link.group
    }

    /// Whether the server answered the first `ClientHello` with a
    /// `HelloRetryRequest`. Final once
    /// [`key_exchange_group`](Self::key_exchange_group) is `Some`.
    #[must_use]
    pub const fn hello_retried(&self) -> bool {
        self.link.hello_retried
    }

    /// The server's `record_size_limit` (RFC 8449), capped at 2^14 + 1,
    /// once the handshake is complete and when the server sent one: the
    /// longest `TLSInnerPlaintext` the client protects in one record.
    #[must_use]
    pub const fn peer_record_size_limit(&self) -> Option<u16> {
        self.link.peer_record_size_limit
    }

    /// The signature scheme the server signed its `CertificateVerify`
    /// with (§4.4.3), once the handshake is complete.
    #[must_use]
    pub const fn peer_signature_scheme(&self) -> Option<SignatureScheme> {
        self.link.peer_signature_scheme
    }

    /// The ALPN protocol the server chose, as listed in the
    /// configuration, once the handshake is complete.
    #[must_use]
    pub const fn alpn(&self) -> Option<&'c [u8]> {
        self.link.alpn
    }

    /// Keying material exported from the connection (RFC 8446 §7.5):
    /// `TLS-Exporter(label, context, out.len())` written into `out`. An
    /// empty `context` is the same as none. It stays available after
    /// `close_notify` either way.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] before the handshake completes or for an
    /// empty `label` (`HkdfLabel.label` is `opaque<7..255>`, RFC 8446 §7.1);
    /// [`Error::MessageTooLong`] when `label` is longer than 249 bytes or
    /// `out` longer than 255 times the hash length of the cipher suite;
    /// the connection's error once it failed.
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::client::{Connection, ServerCertVerifier};
    ///
    /// /// The `tls-exporter` channel binding of RFC 9266.
    /// fn channel_binding<V: ServerCertVerifier>(conn: &Connection<'_, '_, V>) -> Result<[u8; 32], Error> {
    ///     let mut out = [0u8; 32];
    ///     conn.export_keying_material(b"EXPORTER-Channel-Binding", &[], &mut out)?;
    ///     Ok(out)
    /// }
    /// ```
    pub fn export_keying_material(
        &self,
        label: &[u8],
        context: &[u8],
        out: &mut [u8],
    ) -> Result<(), Error> {
        self.check_failed()?;
        self.state.export(label, context, out)
    }
}
