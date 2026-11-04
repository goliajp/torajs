//! Record headers and content types (§5.1, §5.2).

use core::fmt;

use super::{HEADER_LEN, MAX_CIPHERTEXT_LEN, MAX_PLAINTEXT_LEN, TLS12};
use crate::error::Error;

/// The type of a record's content (§5.1).
///
/// ```
/// use torajs_tls::record::ContentType;
///
/// assert_eq!(ContentType::try_from(22), Ok(ContentType::Handshake));
/// assert_eq!(u8::from(ContentType::ApplicationData), 23);
/// assert!(ContentType::try_from(24).is_err());
/// assert_eq!(ContentType::ApplicationData.to_string(), "application_data");
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContentType {
    /// `change_cipher_spec(20)`, sent only for middlebox compatibility.
    ChangeCipherSpec,
    /// `alert(21)`.
    Alert,
    /// `handshake(22)`.
    Handshake,
    /// `application_data(23)`.
    ApplicationData,
}

impl TryFrom<u8> for ContentType {
    type Error = Error;

    /// # Errors
    ///
    /// [`Error::UnexpectedContentType`] for a code RFC 8446 does not
    /// define (RFC 8446 §5).
    fn try_from(code: u8) -> Result<Self, Error> {
        match code {
            20 => Ok(ContentType::ChangeCipherSpec),
            21 => Ok(ContentType::Alert),
            22 => Ok(ContentType::Handshake),
            23 => Ok(ContentType::ApplicationData),
            _ => Err(Error::UnexpectedContentType),
        }
    }
}

impl From<ContentType> for u8 {
    fn from(content_type: ContentType) -> u8 {
        match content_type {
            ContentType::ChangeCipherSpec => 20,
            ContentType::Alert => 21,
            ContentType::Handshake => 22,
            ContentType::ApplicationData => 23,
        }
    }
}

impl fmt::Display for ContentType {
    /// The name RFC 8446 §5.1 gives the type, as in `application_data`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ContentType::ChangeCipherSpec => "change_cipher_spec",
            ContentType::Alert => "alert",
            ContentType::Handshake => "handshake",
            ContentType::ApplicationData => "application_data",
        })
    }
}

/// The five bytes in front of every record.
///
/// ```
/// use torajs_tls::record::{ContentType, RecordHeader};
///
/// let header = RecordHeader::parse(&[0x16, 0x03, 0x01, 0x00, 0xc4])?;
/// assert_eq!(header.content_type(), ContentType::Handshake);
/// assert_eq!(header.fragment_len(), 0xc4);
/// assert_eq!(header.legacy_version(), 0x0301);
/// header.check_plaintext()?;
/// assert_eq!(header.encode(), [0x16, 0x03, 0x01, 0x00, 0xc4]);
/// # Ok::<(), torajs_tls::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RecordHeader {
    content_type: ContentType,
    legacy_version: u16,
    len: u16,
}

impl RecordHeader {
    /// A header for a fragment of `fragment_len` bytes, with legacy
    /// version 0x0303.
    ///
    /// # Errors
    ///
    /// [`Error::MessageTooLong`] when `fragment_len` exceeds
    /// [`MAX_CIPHERTEXT_LEN`].
    pub fn new(content_type: ContentType, fragment_len: usize) -> Result<Self, Error> {
        match u16::try_from(fragment_len) {
            Ok(len) if fragment_len <= MAX_CIPHERTEXT_LEN => Ok(RecordHeader {
                content_type,
                legacy_version: TLS12,
                len,
            }),
            _ => Err(Error::MessageTooLong),
        }
    }

    /// Returns a copy carrying `legacy_version`: 0x0301 is allowed on an
    /// initial `ClientHello` (§5.1), 0x0303 is required everywhere else.
    #[must_use]
    pub const fn with_legacy_version(self, legacy_version: u16) -> Self {
        RecordHeader {
            legacy_version,
            ..self
        }
    }

    /// Reads a header. The legacy version is kept but not checked, as
    /// §5.1 requires.
    ///
    /// # Errors
    ///
    /// [`Error::UnexpectedContentType`] for an unknown content type;
    /// [`Error::RecordOverflow`] when the length exceeds
    /// [`MAX_CIPHERTEXT_LEN`] (§5.2).
    pub fn parse(bytes: &[u8; HEADER_LEN]) -> Result<Self, Error> {
        let [content_type, v0, v1, l0, l1] = *bytes;
        let content_type = ContentType::try_from(content_type)?;
        let len = u16::from_be_bytes([l0, l1]);
        if usize::from(len) > MAX_CIPHERTEXT_LEN {
            return Err(Error::RecordOverflow);
        }
        Ok(RecordHeader {
            content_type,
            legacy_version: u16::from_be_bytes([v0, v1]),
            len,
        })
    }

    /// Checks the rules of an unprotected record (`TLSPlaintext`, §5.1).
    ///
    /// A `change_cipher_spec` record must be one byte long (§5); that the
    /// byte is 0x01 is for the caller to check once the fragment is in.
    ///
    /// # Errors
    ///
    /// [`Error::RecordOverflow`] when the fragment exceeds
    /// [`MAX_PLAINTEXT_LEN`]; [`Error::BadChangeCipherSpec`] for a
    /// `change_cipher_spec` fragment of any length but one;
    /// [`Error::EmptyFragment`] for an empty handshake or alert fragment.
    pub fn check_plaintext(&self) -> Result<(), Error> {
        if self.fragment_len() > MAX_PLAINTEXT_LEN {
            return Err(Error::RecordOverflow);
        }
        if self.content_type == ContentType::ChangeCipherSpec && self.fragment_len() != 1 {
            return Err(Error::BadChangeCipherSpec);
        }
        check_fragment(self.content_type, self.fragment_len())
    }

    /// The encoded header.
    #[must_use]
    pub fn encode(&self) -> [u8; HEADER_LEN] {
        let [v0, v1] = self.legacy_version.to_be_bytes();
        let [l0, l1] = self.len.to_be_bytes();
        [self.content_type.into(), v0, v1, l0, l1]
    }

    /// The content type.
    #[must_use]
    pub const fn content_type(&self) -> ContentType {
        self.content_type
    }

    /// The legacy version, as read or set.
    #[must_use]
    pub const fn legacy_version(&self) -> u16 {
        self.legacy_version
    }

    /// Length of the fragment after the header.
    #[must_use]
    pub const fn fragment_len(&self) -> usize {
        self.len as usize
    }

    /// Length of the whole record, header included.
    #[must_use]
    pub const fn record_len(&self) -> usize {
        HEADER_LEN + self.fragment_len()
    }
}

/// Zero-length fragments are allowed for application data only (§5.1).
pub(super) fn check_fragment(content_type: ContentType, len: usize) -> Result<(), Error> {
    if len == 0 && content_type != ContentType::ApplicationData {
        return Err(Error::EmptyFragment);
    }
    Ok(())
}
