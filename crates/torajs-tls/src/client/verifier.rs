//! [`ServerCertVerifier`], the check of the server's certificate chain
//! that a client is built with, and [`ServerCheck`], that check together
//! with the name and time it is made for.

use torajs_x509::{Cert, ServerName, UnixTime, Verifier};

use crate::rejection::Rejection;

/// Decides whether the server's certificate chain identifies the server.
///
/// The handshake parses the end-entity certificate, then hands it, the
/// other certificates in the order the server sent them, the name the
/// client expects and the current time to this check (§4.4.2). An
/// [`Err`] ends the handshake: a [`Rejection`] made from an X.509 error
/// with [`Error::Certificate`](crate::Error::Certificate) and the alert
/// [`Error::alert`](crate::Error::alert) gives for it, one made with
/// [`Rejection::with_alert`] with
/// [`Error::CertificateRejected`](crate::Error::CertificateRejected) and
/// the alert it names.
///
/// [`torajs_x509::Verifier`] implements it with path building to a set
/// of trust anchors; a caller may supply its own check instead, such as
/// pinning one certificate.
///
/// ```
/// use torajs_tls::Rejection;
/// use torajs_tls::client::ServerCertVerifier;
/// use torajs_x509::{Cert, Error, ServerName, UnixTime};
///
/// /// Trusts one certificate, for any name.
/// struct Pinned<'p>(&'p [u8]);
///
/// impl ServerCertVerifier for Pinned<'_> {
///     fn verify_server_cert<'a>(
///         &self,
///         end_entity: &Cert<'a>,
///         _intermediates: &[&'a [u8]],
///         _server_name: &ServerName<'_>,
///         _now: UnixTime,
///     ) -> Result<(), Rejection> {
///         if end_entity.tbs() == Cert::parse(self.0)?.tbs() {
///             Ok(())
///         } else {
///             Err(Error::UnknownIssuer.into())
///         }
///     }
/// }
/// ```
///
/// The certificates borrow the receive buffer and are gone once the
/// handshake moves on. A caller that wants the server's certificate
/// afterwards wraps its verifier and copies [`Cert::der`] into a buffer
/// of its own, keeping the copy only when the chain is accepted; the
/// connection is then given a reference to the wrapper, which the caller
/// still holds:
///
/// ```
/// use core::cell::{Cell, Ref, RefCell};
///
/// use torajs_tls::Rejection;
/// use torajs_tls::client::ServerCertVerifier;
/// use torajs_x509::{Cert, ServerName, UnixTime};
///
/// /// Runs `inner`, then keeps the end-entity certificate it accepted.
/// struct KeepLeaf<V> {
///     inner: V,
///     der: RefCell<[u8; 4096]>,
///     len: Cell<usize>,
/// }
///
/// impl<V: ServerCertVerifier> ServerCertVerifier for KeepLeaf<V> {
///     fn verify_server_cert<'a>(
///         &self,
///         end_entity: &Cert<'a>,
///         intermediates: &[&'a [u8]],
///         server_name: &ServerName<'_>,
///         now: UnixTime,
///     ) -> Result<(), Rejection> {
///         self.inner
///             .verify_server_cert(end_entity, intermediates, server_name, now)?;
///         let der = end_entity.der();
///         if let Some(room) = self.der.borrow_mut().get_mut(..der.len()) {
///             room.copy_from_slice(der);
///             self.len.set(der.len());
///         }
///         Ok(())
///     }
/// }
///
/// impl<V> KeepLeaf<V> {
///     /// The accepted end-entity certificate, once the handshake has
///     /// checked it and when it fits the buffer.
///     fn leaf(&self) -> Option<Ref<'_, [u8]>> {
///         let len = self.len.get();
///         (len > 0).then(|| Ref::map(self.der.borrow(), |der| &der[..len]))
///     }
/// }
/// ```
pub trait ServerCertVerifier {
    /// Checks `end_entity`, with `intermediates` available to build a
    /// path, for `server_name` at `now`.
    ///
    /// # Errors
    ///
    /// Why the chain is refused.
    fn verify_server_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        server_name: &ServerName<'_>,
        now: UnixTime,
    ) -> Result<(), Rejection>;
}

impl ServerCertVerifier for Verifier<'_> {
    fn verify_server_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        server_name: &ServerName<'_>,
        now: UnixTime,
    ) -> Result<(), Rejection> {
        Verifier::verify_server_cert(self, end_entity, intermediates, server_name, now)?;
        Ok(())
    }
}

impl<V: ServerCertVerifier + ?Sized> ServerCertVerifier for &V {
    fn verify_server_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        server_name: &ServerName<'_>,
        now: UnixTime,
    ) -> Result<(), Rejection> {
        (**self).verify_server_cert(end_entity, intermediates, server_name, now)
    }
}

/// How the server's certificate chain is checked: by which
/// [`ServerCertVerifier`], for which name, at what time. A
/// [`ServerFlight`](super::ServerFlight) or a
/// [`Connection`](super::Connection) is made with one.
///
/// The name is the one the chain must identify the server by. When the
/// configuration sends a name in `server_name`, the chain is checked
/// for that name, and a name given here must be the same (ASCII case
/// aside) or be left out; otherwise a name must be given here, normally
/// the server's IP address. The constructor that takes the check reports
/// [`Error::InvalidServerName`](crate::Error::InvalidServerName) when
/// neither holds.
///
/// ```
/// use torajs_tls::client::ServerCheck;
/// use torajs_tls::torajs_x509::{ServerName, UnixTime, Verifier};
///
/// let now = UnixTime::from_secs(1_800_000_000);
/// let check = ServerCheck::new(Verifier::new(&[]), now)
///     .with_server_name(ServerName::try_from("192.0.2.1")?);
/// assert_eq!(check.now(), now);
/// assert!(check.server_name().is_some());
/// # Ok::<(), torajs_tls::torajs_x509::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ServerCheck<'c, V> {
    verifier: V,
    server_name: Option<ServerName<'c>>,
    now: UnixTime,
}

impl<'c, V> ServerCheck<'c, V> {
    /// A check by `verifier` at `now`, for the name the configuration
    /// sends in `server_name`.
    #[must_use]
    pub const fn new(verifier: V, now: UnixTime) -> Self {
        ServerCheck {
            verifier,
            server_name: None,
            now,
        }
    }

    /// Checks the chain for `name`.
    #[must_use]
    pub fn with_server_name(self, name: ServerName<'c>) -> Self {
        ServerCheck {
            server_name: Some(name),
            ..self
        }
    }

    /// The verifier.
    #[must_use]
    pub const fn verifier(&self) -> &V {
        &self.verifier
    }

    /// The name given to check the chain for, if any.
    #[must_use]
    pub const fn server_name(&self) -> Option<ServerName<'c>> {
        self.server_name
    }

    /// The time the chain is checked at.
    #[must_use]
    pub const fn now(&self) -> UnixTime {
        self.now
    }

    /// The parts: the verifier, the name given and the time.
    pub(super) fn into_parts(self) -> (V, Option<ServerName<'c>>, UnixTime) {
        (self.verifier, self.server_name, self.now)
    }
}
