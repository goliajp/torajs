//! Identifier octets.

const CONTEXT: u8 = 0x80;
const CONSTRUCTED: u8 = 0x20;
// tag numbers from 31 up need the high-tag-number form (X.690 §8.1.2.4),
// which no X.509 structure uses
pub(super) const HIGH_TAG_NUMBER: u8 = 0x1f;

/// An identifier octet: class, constructed bit and a tag number below 31.
///
/// ```
/// use torajs_x509::der::{Reader, Tag};
///
/// // [0] EXPLICIT INTEGER 2, the version field of a v3 certificate
/// assert_eq!(Tag::context_constructed(0).as_u8(), 0xa0);
/// let mut r = Reader::new(&[0xa0, 0x03, 0x02, 0x01, 0x02]);
/// assert!(r.peek(Tag::context_constructed(0)));
/// let version = r.read_explicit(0, |r| r.read_u64())?;
/// assert_eq!(version, 2);
/// # Ok::<(), torajs_x509::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tag(u8);

impl Tag {
    /// `BOOLEAN`
    pub const BOOLEAN: Tag = Tag(0x01);
    /// `INTEGER`
    pub const INTEGER: Tag = Tag(0x02);
    /// `BIT STRING`
    pub const BIT_STRING: Tag = Tag(0x03);
    /// `OCTET STRING`
    pub const OCTET_STRING: Tag = Tag(0x04);
    /// `NULL`
    pub const NULL: Tag = Tag(0x05);
    /// `OBJECT IDENTIFIER`
    pub const OID: Tag = Tag(0x06);
    /// `UTF8String`
    pub const UTF8_STRING: Tag = Tag(0x0c);
    /// `PrintableString`
    pub const PRINTABLE_STRING: Tag = Tag(0x13);
    /// `IA5String`
    pub const IA5_STRING: Tag = Tag(0x16);
    /// `UTCTime`
    pub const UTC_TIME: Tag = Tag(0x17);
    /// `GeneralizedTime`
    pub const GENERALIZED_TIME: Tag = Tag(0x18);
    /// `SEQUENCE` and `SEQUENCE OF` (always constructed)
    pub const SEQUENCE: Tag = Tag(0x30);
    /// `SET` and `SET OF` (always constructed)
    pub const SET: Tag = Tag(0x31);

    /// The context-specific constructed tag `[n]`, as used by `EXPLICIT`
    /// tagging and by `IMPLICIT` tagging of a constructed type.
    ///
    /// # Panics
    ///
    /// When `n` is 31 or more; those tags need the high-tag-number form,
    /// which this reader does not accept.
    #[must_use]
    pub const fn context_constructed(n: u8) -> Tag {
        assert!(n < HIGH_TAG_NUMBER, "tag number out of range");
        Tag(CONTEXT | CONSTRUCTED | n)
    }

    /// The context-specific primitive tag `[n]`, as used by `IMPLICIT`
    /// tagging of a primitive type.
    ///
    /// # Panics
    ///
    /// When `n` is 31 or more, as for [`Tag::context_constructed`].
    #[must_use]
    pub const fn context_primitive(n: u8) -> Tag {
        assert!(n < HIGH_TAG_NUMBER, "tag number out of range");
        Tag(CONTEXT | n)
    }

    /// The identifier octet.
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self.0
    }

    pub(super) const fn from_u8(id: u8) -> Tag {
        Tag(id)
    }
}
