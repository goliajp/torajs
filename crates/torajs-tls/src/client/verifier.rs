//! [`ServerCertVerifier`], the check of the server's certificate chain
//! that a client is built with.

use torajs_x509::{Cert, Error, ServerName, UnixTime, Verifier};

/// Decides whether the server's certificate chain identifies the server.
///
/// The handshake parses the end-entity certificate, then hands it, the
/// other certificates in the order the server sent them, the name the
/// client expects and the current time to this check (§4.4.2). An
/// [`Err`] ends the handshake with the alert
/// [`Error::alert`](crate::Error::alert) gives for
/// [`Error::Certificate`](crate::Error::Certificate).
///
/// [`torajs_x509::Verifier`] implements it with path building to a set
/// of trust anchors; a caller may supply its own check instead, such as
/// pinning one certificate.
///
/// ```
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
///     ) -> Result<(), Error> {
///         if end_entity.tbs() == Cert::parse(self.0)?.tbs() {
///             Ok(())
///         } else {
///             Err(Error::UnknownIssuer)
///         }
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
    ) -> Result<(), Error>;
}

impl ServerCertVerifier for Verifier<'_> {
    fn verify_server_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        server_name: &ServerName<'_>,
        now: UnixTime,
    ) -> Result<(), Error> {
        Verifier::verify_server_cert(self, end_entity, intermediates, server_name, now).map(|_| ())
    }
}

impl<V: ServerCertVerifier + ?Sized> ServerCertVerifier for &V {
    fn verify_server_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        server_name: &ServerName<'_>,
        now: UnixTime,
    ) -> Result<(), Error> {
        (**self).verify_server_cert(end_entity, intermediates, server_name, now)
    }
}
