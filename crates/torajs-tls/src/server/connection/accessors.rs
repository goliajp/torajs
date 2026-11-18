//! What a server [`Connection`] tells about itself: its progress, what
//! it chose, keying material exported from it, and its `Debug`.

use core::fmt;

use super::Connection;
use super::state::State;
use crate::cipher_suite::CipherSuite;
use crate::conn::Closing;
use crate::error::Error;
use crate::registry::{NamedGroup, SignatureScheme};
use crate::server::client_auth::ClientAuth;
use crate::server::client_auth::sealed::Hook;

impl<'c, A: ClientAuth> Connection<'c, '_, A> {
    /// Whether the handshake is still going on: until the client's
    /// `Finished` checked out.
    #[must_use]
    pub const fn is_handshaking(&self) -> bool {
        self.state.is_handshaking()
    }

    /// Whether the client sent `close_notify`: no more application data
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

    /// The cipher suite the server chose, once it answered the client.
    #[must_use]
    pub const fn cipher_suite(&self) -> Option<CipherSuite> {
        self.link.suite
    }

    /// The group of the key exchange, once the server's `ServerHello`
    /// went out.
    ///
    /// ```
    /// use torajs_tls::server::Connection;
    ///
    /// /// One line on what the handshake settled, for a log.
    /// fn summary(conn: &Connection<'_, '_>) -> String {
    ///     let group = conn.key_exchange_group().map(|g| g.to_string());
    ///     let scheme = conn.signature_scheme().map(|s| s.to_string());
    ///     format!(
    ///         "sni={} group={} retried={} signed_with={}",
    ///         conn.server_name().unwrap_or("-"),
    ///         group.as_deref().unwrap_or("-"),
    ///         conn.hello_retried(),
    ///         scheme.as_deref().unwrap_or("-"),
    ///     )
    /// }
    /// ```
    #[must_use]
    pub const fn key_exchange_group(&self) -> Option<NamedGroup> {
        self.link.group
    }

    /// Whether the server answered the first `ClientHello` with a
    /// `HelloRetryRequest`.
    #[must_use]
    pub const fn hello_retried(&self) -> bool {
        self.link.hello_retried
    }

    /// The scheme of the server's `CertificateVerify`, once it went out.
    #[must_use]
    pub const fn signature_scheme(&self) -> Option<SignatureScheme> {
        self.link.signature_scheme
    }

    /// Which credential the server authenticated with, once its flight
    /// went out: its index in the list given to
    /// [`ServerConfig::from_credentials`](crate::server::ServerConfig::from_credentials),
    /// `0` for a configuration made with
    /// [`ServerConfig::new`](crate::server::ServerConfig::new). `None`
    /// before, and when no credential had a scheme the client takes.
    #[must_use]
    pub const fn credential_index(&self) -> Option<usize> {
        self.link.credential
    }

    /// The scheme of the client's `CertificateVerify`, once the
    /// handshake is complete: `Some` exactly when the client
    /// authenticated with a certificate the verifier accepted, which
    /// only a connection made with
    /// [`with_client_check`](Connection::with_client_check) asks for.
    /// The schemes the client offered are
    /// [`peer_signature_algorithms`](Self::peer_signature_algorithms).
    #[must_use]
    pub fn peer_signature_scheme(&self) -> Option<SignatureScheme> {
        self.auth.peer_scheme()
    }

    /// The ALPN protocol the server chose, as listed in its
    /// configuration, once its flight went out.
    #[must_use]
    pub const fn alpn(&self) -> Option<&'c [u8]> {
        self.link.alpn
    }

    /// The host name the client sent in `server_name` (RFC 6066 §3), once
    /// the server answered it; `None` when it sent none, or a name that
    /// is not a DNS name.
    #[must_use]
    pub fn server_name(&self) -> Option<&str> {
        let name = &self.link.server_name[..self.link.server_name_len];
        if name.is_empty() {
            return None;
        }
        core::str::from_utf8(name).ok()
    }

    /// The code points of the client's `signature_algorithms` (§4.2.3),
    /// in the order it sent them, once the server answered its
    /// `ClientHello`; empty before. Code points this crate has no
    /// [`SignatureScheme`] for are included. They are kept only in the
    /// store given to
    /// [`keep_peer_signature_algorithms`](Self::keep_peer_signature_algorithms),
    /// the first ones, as many as it holds: a list of exactly that length
    /// may have been longer. Without a store the list is always empty.
    /// Not to be confused with
    /// [`peer_signature_scheme`](Self::peer_signature_scheme), the one
    /// scheme of the client's `CertificateVerify`.
    #[must_use]
    pub fn peer_signature_algorithms(&self) -> &[u16] {
        &self.link.peer_sigalgs[..self.link.peer_sigalgs_len]
    }

    /// The client's `record_size_limit` (RFC 8449), when it sent one.
    #[must_use]
    pub const fn peer_record_size_limit(&self) -> Option<u16> {
        self.link.peer_record_size_limit
    }

    /// Keying material exported from the connection (RFC 8446 §7.5), as
    /// for the client's
    /// [`export_keying_material`](crate::client::Connection::export_keying_material).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] before the handshake completes or for an
    /// empty `label`; [`Error::MessageTooLong`] when `label` is longer
    /// than 249 bytes or `out` longer than 255 times the hash length of
    /// the cipher suite; the connection's error once it failed.
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::server::Connection;
    ///
    /// /// The `tls-exporter` channel binding of RFC 9266.
    /// fn channel_binding(conn: &Connection<'_, '_>) -> Result<[u8; 32], Error> {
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

impl<'b, A: ClientAuth> Connection<'_, 'b, A> {
    /// Keeps the first code points of the client's
    /// `signature_algorithms` in `store`, as many as it holds, for
    /// [`peer_signature_algorithms`](Self::peer_signature_algorithms):
    /// the `ClientHello` is gone from the receive buffer by the time the
    /// list is asked for, so a connection keeps it only where its caller
    /// asks, and one that never asks pays nothing for it. The scheme of
    /// the server's signature is chosen from the whole list whatever
    /// `store` holds.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] once the handshake has moved past waiting
    /// for the first `ClientHello`, or the connection failed, which keeps
    /// the store given before, if any.
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::server::Connection;
    ///
    /// /// Makes `conn` keep up to 64 code points in `store`.
    /// fn keep<'b>(conn: &mut Connection<'_, 'b>, store: &'b mut [u16; 64]) -> Result<(), Error> {
    ///     conn.keep_peer_signature_algorithms(store)
    /// }
    /// ```
    pub fn keep_peer_signature_algorithms(&mut self, store: &'b mut [u16]) -> Result<(), Error> {
        if !matches!(self.state, State::Hello) {
            return Err(Error::InvalidConfig);
        }
        self.link.peer_sigalgs = store;
        Ok(())
    }
}

impl<A: ClientAuth> fmt::Debug for Connection<'_, '_, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection")
            .field("state", &self.state.name())
            .field("client_auth", &(self.auth.request_len() != 0))
            .field("cipher_suite", &self.link.suite)
            .field("peer_closed", &self.link.peer_closed)
            .field("closing", &self.link.closing)
            .field("unread", &self.recv.plain.len())
            .field("unsent", &self.link.send.pending().len())
            .finish_non_exhaustive()
    }
}
