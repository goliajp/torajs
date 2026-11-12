//! Alert messages (RFC 8446 §6).

use core::fmt;

use crate::error::Error;

macro_rules! alert_descriptions {
    ($($(#[$doc:meta])* $variant:ident = $code:literal, $name:literal;)*) => {
        /// The `AlertDescription` of an alert (RFC 8446 §6).
        ///
        /// Every value of a byte maps to exactly one description: the ones
        /// RFC 8446 names get a variant of their own, any other value is
        /// kept in [`AlertDescription::Unknown`]. RFC 8446 §6 has unknown
        /// descriptions treated as error alerts.
        ///
        /// An `Unknown` never holds a named code, so two descriptions are
        /// equal exactly when their codes are, and the constants can be
        /// used as `match` patterns.
        ///
        /// ```
        /// use torajs_tls::AlertDescription;
        ///
        /// assert_eq!(AlertDescription::from(50), AlertDescription::DecodeError);
        /// assert_eq!(u8::from(AlertDescription::BadRecordMac), 20);
        /// assert!(matches!(
        ///     AlertDescription::from(255),
        ///     AlertDescription::Unknown(u) if u.code() == 255
        /// ));
        /// assert_eq!(AlertDescription::CloseNotify.to_string(), "close_notify");
        /// ```
        #[non_exhaustive]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum AlertDescription {
            $($(#[$doc])* $variant,)*
            /// A code RFC 8446 does not name.
            Unknown(UnknownDescription),
        }

        impl From<u8> for AlertDescription {
            fn from(code: u8) -> Self {
                match code {
                    $($code => AlertDescription::$variant,)*
                    other => AlertDescription::Unknown(UnknownDescription(other)),
                }
            }
        }

        impl From<AlertDescription> for u8 {
            fn from(description: AlertDescription) -> u8 {
                match description {
                    $(AlertDescription::$variant => $code,)*
                    AlertDescription::Unknown(unknown) => unknown.0,
                }
            }
        }

        impl fmt::Display for AlertDescription {
            /// The name RFC 8446 gives the code, or `unknown(<code>)`.
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $(AlertDescription::$variant => f.write_str($name),)*
                    AlertDescription::Unknown(unknown) => write!(f, "unknown({})", unknown.0),
                }
            }
        }
    };
}

alert_descriptions! {
    /// The sender will send no more messages on this connection.
    CloseNotify = 0, "close_notify";
    /// An inappropriate message, such as a wrong handshake message or
    /// premature application data, was received.
    UnexpectedMessage = 10, "unexpected_message";
    /// A record could not be deprotected.
    BadRecordMac = 20, "bad_record_mac";
    /// A record was longer than allowed.
    RecordOverflow = 22, "record_overflow";
    /// No acceptable set of security parameters could be negotiated.
    HandshakeFailure = 40, "handshake_failure";
    /// A certificate was corrupt or had a signature that did not verify.
    BadCertificate = 42, "bad_certificate";
    /// A certificate was of an unsupported type.
    UnsupportedCertificate = 43, "unsupported_certificate";
    /// A certificate was revoked by its signer.
    CertificateRevoked = 44, "certificate_revoked";
    /// A certificate has expired or is not currently valid.
    CertificateExpired = 45, "certificate_expired";
    /// Some other issue arose in processing a certificate.
    CertificateUnknown = 46, "certificate_unknown";
    /// A field in the handshake was incorrect or inconsistent.
    IllegalParameter = 47, "illegal_parameter";
    /// No trusted certificate authority could be found for a valid chain.
    UnknownCa = 48, "unknown_ca";
    /// Access control was applied and the sender decided not to proceed.
    AccessDenied = 49, "access_denied";
    /// A message could not be decoded.
    DecodeError = 50, "decode_error";
    /// A handshake cryptographic operation failed.
    DecryptError = 51, "decrypt_error";
    /// The peer's protocol version is recognized but not supported.
    ProtocolVersion = 70, "protocol_version";
    /// The server requires parameters more secure than the client offers.
    InsufficientSecurity = 71, "insufficient_security";
    /// An error unrelated to the peer or the protocol prevents continuing.
    InternalError = 80, "internal_error";
    /// A fallback from a higher protocol version was detected.
    InappropriateFallback = 86, "inappropriate_fallback";
    /// The user is cancelling the handshake.
    UserCanceled = 90, "user_canceled";
    /// A mandatory extension is missing.
    MissingExtension = 109, "missing_extension";
    /// An extension appeared in a message that must not carry it.
    UnsupportedExtension = 110, "unsupported_extension";
    /// The server does not know the name in `server_name`.
    UnrecognizedName = 112, "unrecognized_name";
    /// An invalid or unacceptable OCSP response was provided.
    BadCertificateStatusResponse = 113, "bad_certificate_status_response";
    /// No acceptable PSK identity was offered.
    UnknownPskIdentity = 115, "unknown_psk_identity";
    /// The server requires a client certificate and none was sent.
    CertificateRequired = 116, "certificate_required";
    /// None of the client's application protocols is supported.
    NoApplicationProtocol = 120, "no_application_protocol";
}

/// An alert description code RFC 8446 does not name, held by
/// [`AlertDescription::Unknown`].
///
/// Only [`AlertDescription::from`] makes one, so it never holds a code
/// that has a variant of its own.
///
/// ```
/// use torajs_tls::AlertDescription;
///
/// let AlertDescription::Unknown(code) = AlertDescription::from(255) else {
///     unreachable!("255 has no name in RFC 8446");
/// };
/// assert_eq!(code.code(), 255);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UnknownDescription(u8);

impl UnknownDescription {
    /// The code.
    #[must_use]
    pub const fn code(self) -> u8 {
        self.0
    }
}

/// An alert level code RFC 8446 does not name, held by
/// [`AlertLevel::Unknown`].
///
/// Only [`AlertLevel::from`] makes one, so it is never 1 or 2.
///
/// ```
/// use torajs_tls::AlertLevel;
///
/// let AlertLevel::Unknown(code) = AlertLevel::from(7) else {
///     unreachable!("7 is neither warning nor fatal");
/// };
/// assert_eq!(code.code(), 7);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UnknownLevel(u8);

impl UnknownLevel {
    /// The code.
    #[must_use]
    pub const fn code(self) -> u8 {
        self.0
    }
}

/// The `AlertLevel` of an alert (RFC 8446 §6).
///
/// TLS 1.3 conveys severity by the description, not the level: every
/// alert other than `close_notify` and `user_canceled` is an error alert
/// whatever level it carries. The level is kept for completeness.
///
/// As for [`AlertDescription`], an `Unknown` never holds a named code, so
/// two levels are equal exactly when their codes are.
///
/// ```
/// use torajs_tls::AlertLevel;
///
/// assert_eq!(AlertLevel::from(2), AlertLevel::Fatal);
/// assert_eq!(u8::from(AlertLevel::Warning), 1);
/// assert!(matches!(AlertLevel::from(7), AlertLevel::Unknown(u) if u.code() == 7));
/// assert_eq!(AlertLevel::Warning.to_string(), "warning");
/// assert_eq!(AlertLevel::from(7).to_string(), "unknown(7)");
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlertLevel {
    /// `warning(1)`.
    Warning,
    /// `fatal(2)`.
    Fatal,
    /// A code RFC 8446 does not name.
    Unknown(UnknownLevel),
}

impl From<u8> for AlertLevel {
    fn from(code: u8) -> Self {
        match code {
            1 => AlertLevel::Warning,
            2 => AlertLevel::Fatal,
            other => AlertLevel::Unknown(UnknownLevel(other)),
        }
    }
}

impl From<AlertLevel> for u8 {
    fn from(level: AlertLevel) -> u8 {
        match level {
            AlertLevel::Warning => 1,
            AlertLevel::Fatal => 2,
            AlertLevel::Unknown(unknown) => unknown.0,
        }
    }
}

impl fmt::Display for AlertLevel {
    /// The name RFC 8446 gives the code, or `unknown(<code>)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AlertLevel::Warning => f.write_str("warning"),
            AlertLevel::Fatal => f.write_str("fatal"),
            AlertLevel::Unknown(unknown) => write!(f, "unknown({})", unknown.0),
        }
    }
}

/// One alert message: a level and a description (RFC 8446 §6).
///
/// ```
/// use torajs_tls::{Alert, AlertDescription, AlertLevel};
///
/// let alert = Alert::parse(&[0x02, 0x14])?;
/// assert_eq!(alert.level(), AlertLevel::Fatal);
/// assert_eq!(alert.description(), AlertDescription::BadRecordMac);
/// assert_eq!(Alert::new(AlertLevel::Fatal, AlertDescription::BadRecordMac).encode(), [0x02, 0x14]);
/// assert_eq!(alert.to_string(), "fatal bad_record_mac");
/// # Ok::<(), torajs_tls::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Alert {
    level: AlertLevel,
    description: AlertDescription,
}

impl Alert {
    /// Length of an encoded alert in bytes.
    pub const LEN: usize = 2;

    /// An alert with the given level and description.
    #[must_use]
    pub const fn new(level: AlertLevel, description: AlertDescription) -> Self {
        Alert { level, description }
    }

    /// A fatal alert, the level RFC 8446 §6.2 requires for every error
    /// alert.
    #[must_use]
    pub const fn fatal(description: AlertDescription) -> Self {
        Alert::new(AlertLevel::Fatal, description)
    }

    /// Reads the content of an alert record. A record carries exactly one
    /// alert (RFC 8446 §5.1), so `content` must be two bytes long.
    ///
    /// # Errors
    ///
    /// [`Error::DecodeError`] when `content` is not exactly two bytes.
    pub fn parse(content: &[u8]) -> Result<Self, Error> {
        match content {
            &[level, description] => Ok(Alert::new(level.into(), description.into())),
            _ => Err(Error::DecodeError),
        }
    }

    /// The two bytes of the alert, level first.
    #[must_use]
    pub fn encode(&self) -> [u8; Alert::LEN] {
        [self.level.into(), self.description.into()]
    }

    /// The level.
    #[must_use]
    pub const fn level(&self) -> AlertLevel {
        self.level
    }

    /// The description.
    #[must_use]
    pub const fn description(&self) -> AlertDescription {
        self.description
    }
}

impl fmt::Display for Alert {
    /// The level and the description, as in `fatal bad_record_mac`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.level, self.description)
    }
}
