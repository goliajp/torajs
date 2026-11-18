//! [`Rejection`], why a certificate verifier refuses the peer's chain.

use core::fmt;

use crate::alert::AlertDescription;
use crate::error::{Error, certificate_alert};

/// Why a certificate verifier refuses the peer's chain: an X.509 error,
/// answered with the alert [`Error::alert`] gives for
/// [`Error::Certificate`], or a reason of the verifier's own, answered
/// with the alert it names.
///
/// An X.509 error converts into one with `?` or [`From`]; a verifier
/// that refuses for its own reason, such as access control, makes one
/// with [`Rejection::with_alert`].
///
/// ```
/// use torajs_tls::{AlertDescription, Rejection};
/// use torajs_tls::torajs_x509::Error;
///
/// let expired = Rejection::from(Error::CertExpired);
/// assert_eq!(expired.alert(), AlertDescription::CertificateExpired);
/// assert_eq!(expired.certificate_error(), Some(Error::CertExpired));
///
/// let denied = Rejection::with_alert(AlertDescription::AccessDenied).ok_or("not an error")?;
/// assert_eq!(denied.alert(), AlertDescription::AccessDenied);
/// assert_eq!(denied.certificate_error(), None);
/// assert!(Rejection::with_alert(AlertDescription::CloseNotify).is_none());
/// # Ok::<(), &str>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rejection(Reason);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Reason {
    Certificate(torajs_x509::Error),
    Alert(AlertDescription),
}

impl Rejection {
    /// A refusal for a reason of the verifier's own, answered with
    /// `alert`. The usual ones are the certificate alerts of RFC 8446
    /// §6.2 (`bad_certificate`, `unsupported_certificate`,
    /// `certificate_revoked`, `certificate_expired`,
    /// `certificate_unknown`, `unknown_ca`), `access_denied` and
    /// `handshake_failure`.
    ///
    /// `None` for an alert that is not an error (`close_notify`,
    /// `user_canceled`), since the alert of a failed connection is
    /// fatal, and for [`AlertDescription::Unknown`], a code this crate
    /// does not name.
    #[must_use]
    pub const fn with_alert(alert: AlertDescription) -> Option<Self> {
        match alert {
            AlertDescription::CloseNotify
            | AlertDescription::UserCanceled
            | AlertDescription::Unknown(_) => None,
            alert => Some(Rejection(Reason::Alert(alert))),
        }
    }

    /// The alert the connection sends for it.
    #[must_use]
    pub const fn alert(&self) -> AlertDescription {
        match self.0 {
            Reason::Certificate(e) => certificate_alert(e),
            Reason::Alert(alert) => alert,
        }
    }

    /// The X.509 error behind it, when there is one.
    #[must_use]
    pub const fn certificate_error(&self) -> Option<torajs_x509::Error> {
        match self.0 {
            Reason::Certificate(e) => Some(e),
            Reason::Alert(_) => None,
        }
    }
}

impl From<torajs_x509::Error> for Rejection {
    fn from(error: torajs_x509::Error) -> Self {
        Rejection(Reason::Certificate(error))
    }
}

impl From<Rejection> for Error {
    /// [`Error::Certificate`] for an X.509 error,
    /// [`Error::CertificateRejected`] for a reason of the verifier's own.
    fn from(rejection: Rejection) -> Self {
        match rejection.0 {
            Reason::Certificate(e) => Error::Certificate(e),
            Reason::Alert(alert) => Error::CertificateRejected(alert),
        }
    }
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Reason::Certificate(e) => e.fmt(f),
            Reason::Alert(alert) => write!(f, "certificate refused by the verifier ({alert})"),
        }
    }
}

impl core::error::Error for Rejection {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match &self.0 {
            Reason::Certificate(e) => Some(e),
            Reason::Alert(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Rejection;
    use crate::alert::AlertDescription;

    #[test]
    fn with_alert_takes_error_alerts_only() {
        for alert in [
            AlertDescription::CloseNotify,
            AlertDescription::UserCanceled,
            AlertDescription::from(255),
        ] {
            assert_eq!(Rejection::with_alert(alert), None, "{alert}");
        }
        for code in 1..=255u8 {
            let alert = AlertDescription::from(code);
            if matches!(
                alert,
                AlertDescription::UserCanceled | AlertDescription::Unknown(_)
            ) {
                continue;
            }
            let rejection = Rejection::with_alert(alert).unwrap();
            assert_eq!(rejection.alert(), alert);
            assert_eq!(rejection.certificate_error(), None);
        }
    }
}
