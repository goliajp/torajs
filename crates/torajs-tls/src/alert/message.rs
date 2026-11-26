//! [`Alert`], one alert message (RFC 8446 §6).

use core::fmt;

use super::{AlertDescription, AlertLevel};
use crate::error::Error;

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
