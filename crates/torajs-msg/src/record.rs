//! The record format shared by [`Writer`](crate::Writer) and
//! [`Reader`](crate::Reader).
//!
//! A serialized value is a flat sequence of records. Each record is a
//! one-byte tag followed by its payload; multi-byte integers and floats
//! are in native byte order, since writer and reader run in the same
//! process image. Containers are a begin record, their members as further
//! records, and an [`Record::End`]; how members pair up (key then value,
//! index then value) is the deserializer's business, and the reader only
//! checks that every single record is well formed.
//!
//! Every record that creates an object on the receiving side takes the
//! next object number, counted from zero in the order the records appear.
//! Neither side writes the number; both count. A [`Record::BackRef`]
//! names an earlier number, which keeps cycles and shared references.

/// Record tags. Zero is never a tag, so zeroed memory does not parse.
pub(crate) mod tag {
    pub const UNDEFINED: u8 = 1;
    pub const NULL: u8 = 2;
    pub const TRUE: u8 = 3;
    pub const FALSE: u8 = 4;
    pub const NUMBER: u8 = 5;
    pub const BIGINT: u8 = 6;
    pub const STRING: u8 = 7;
    pub const OBJECT: u8 = 8;
    pub const ARRAY: u8 = 9;
    pub const ARRAY_INDEX: u8 = 10;
    pub const MAP: u8 = 11;
    pub const SET: u8 = 12;
    pub const END: u8 = 13;
    pub const DATE: u8 = 14;
    pub const REGEXP: u8 = 15;
    pub const ERROR: u8 = 16;
    pub const BOOLEAN_OBJECT: u8 = 17;
    pub const NUMBER_OBJECT: u8 = 18;
    pub const STRING_OBJECT: u8 = 19;
    pub const ARRAY_BUFFER: u8 = 20;
    pub const VIEW_BEGIN: u8 = 21;
    pub const VIEW_END: u8 = 22;
    pub const BLOB: u8 = 23;
    pub const FILE: u8 = 24;
    pub const BACK_REF: u8 = 25;
    pub const TRANSFER: u8 = 26;
}

pub(crate) const ENC_LATIN1: u8 = 0;
pub(crate) const ENC_UTF16: u8 = 1;

/// A string as it is stored, copied without transcoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Str<'b> {
    /// One byte per code unit.
    Latin1(&'b [u8]),
    /// Two bytes per code unit, native byte order. The slice may be
    /// unaligned; read units through [`Str::utf16_units`].
    Utf16(&'b [u8]),
}

impl<'b> Str<'b> {
    /// The length in code units.
    pub fn len(&self) -> usize {
        match self {
            Str::Latin1(b) => b.len(),
            Str::Utf16(b) => b.len() / 2,
        }
    }

    /// Whether the string has no code units.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The UTF-16 code units of a [`Str::Utf16`]; empty for Latin-1.
    pub fn utf16_units(&self) -> impl Iterator<Item = u16> + 'b {
        let b: &'b [u8] = match self {
            Str::Latin1(_) => &[],
            Str::Utf16(b) => b,
        };
        b.as_chunks::<2>().0.iter().map(|c| u16::from_ne_bytes(*c))
    }
}

/// The limbs of a BigInt magnitude, least significant first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limbs<'b>(pub(crate) &'b [u8]);

impl<'b> Limbs<'b> {
    /// The number of 64-bit limbs.
    pub fn len(&self) -> usize {
        self.0.len() / 8
    }

    /// Whether the magnitude has no limbs.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The limbs, least significant first.
    pub fn iter(&self) -> impl Iterator<Item = u64> + 'b {
        self.0
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| u64::from_ne_bytes(*c))
    }
}

/// Which error constructor a serialized error is rebuilt with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ErrorKind {
    /// `Error`, and any error whose name is not one of the native ones.
    Error = 0,
    /// `EvalError`.
    EvalError = 1,
    /// `RangeError`.
    RangeError = 2,
    /// `ReferenceError`.
    ReferenceError = 3,
    /// `SyntaxError`.
    SyntaxError = 4,
    /// `TypeError`.
    TypeError = 5,
    /// `URIError`.
    UriError = 6,
    /// `DOMException`, which carries its own name string.
    DomException = 7,
}

impl ErrorKind {
    pub(crate) fn from_u8(b: u8) -> Option<ErrorKind> {
        Some(match b {
            0 => ErrorKind::Error,
            1 => ErrorKind::EvalError,
            2 => ErrorKind::RangeError,
            3 => ErrorKind::ReferenceError,
            4 => ErrorKind::SyntaxError,
            5 => ErrorKind::TypeError,
            6 => ErrorKind::UriError,
            7 => ErrorKind::DomException,
            _ => return None,
        })
    }
}

/// The constructor of an array buffer view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[allow(missing_docs)] // the variant names are the constructor names
pub enum ViewKind {
    Int8Array = 0,
    Uint8Array = 1,
    Uint8ClampedArray = 2,
    Int16Array = 3,
    Uint16Array = 4,
    Int32Array = 5,
    Uint32Array = 6,
    Float16Array = 7,
    Float32Array = 8,
    Float64Array = 9,
    BigInt64Array = 10,
    BigUint64Array = 11,
    DataView = 12,
}

impl ViewKind {
    pub(crate) fn from_u8(b: u8) -> Option<ViewKind> {
        use ViewKind::*;
        const ALL: [ViewKind; 13] = [
            Int8Array,
            Uint8Array,
            Uint8ClampedArray,
            Int16Array,
            Uint16Array,
            Int32Array,
            Uint32Array,
            Float16Array,
            Float32Array,
            Float64Array,
            BigInt64Array,
            BigUint64Array,
            DataView,
        ];
        ALL.get(b as usize).copied()
    }
}

/// The length of a view: fixed, or following its resizable buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewLength {
    /// A fixed length, in elements for typed arrays and bytes for a
    /// `DataView`.
    Fixed(u64),
    /// The view tracks the length of its resizable buffer.
    Tracking,
}

/// A serialized `Error`, error subclass or `DOMException`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ErrorRecord<'b> {
    /// The constructor.
    pub kind: ErrorKind,
    /// The `name` of a `DOMException`; `None` for every other kind.
    pub dom_name: Option<Str<'b>>,
    /// The own `message`, if there was one.
    pub message: Option<Str<'b>>,
    /// The `stack`, if there was one.
    pub stack: Option<Str<'b>>,
}

/// One record of a serialized value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Record<'b> {
    /// `undefined`.
    Undefined,
    /// `null`.
    Null,
    /// A boolean primitive.
    Bool(bool),
    /// A number primitive, bit for bit (keeps `-0` and NaN payloads).
    Number(f64),
    /// A BigInt primitive.
    BigInt {
        /// Whether the value is negative.
        negative: bool,
        /// The magnitude.
        limbs: Limbs<'b>,
    },
    /// A string primitive, or a key inside a container.
    String(Str<'b>),
    /// Starts a plain object; (key, value) record pairs follow.
    Object,
    /// Starts an array of the given `length`; ([`Record::ArrayIndex`],
    /// value) pairs follow for the elements present, holes omitted, then
    /// (key, value) pairs for named properties.
    Array {
        /// The `length` property.
        length: u32,
    },
    /// The index of the next array element.
    ArrayIndex(u32),
    /// Starts a `Map`; key and value records alternate.
    Map,
    /// Starts a `Set`; one record per member.
    Set,
    /// Closes the innermost object, array, `Map` or `Set`.
    End,
    /// A `Date` with its time value.
    Date(f64),
    /// A `RegExp`; `lastIndex` is not carried and reads back as 0.
    RegExp {
        /// The `source`.
        source: Str<'b>,
        /// The `flags`.
        flags: Str<'b>,
    },
    /// An error object.
    Error(ErrorRecord<'b>),
    /// A `Boolean` wrapper object.
    BooleanObject(bool),
    /// A `Number` wrapper object.
    NumberObject(f64),
    /// A `String` wrapper object.
    StringObject(Str<'b>),
    /// A copied `ArrayBuffer`.
    ArrayBuffer {
        /// The contents; their length is the byte length.
        bytes: &'b [u8],
        /// The `maxByteLength` of a resizable buffer; `None` if fixed.
        max_byte_length: Option<u64>,
    },
    /// Starts a view; one value record for its buffer follows, then a
    /// [`Record::ViewEnd`].
    ViewBegin(ViewKind),
    /// Finishes a view.
    ViewEnd {
        /// The byte offset into the buffer.
        byte_offset: u64,
        /// The length.
        length: ViewLength,
    },
    /// A `Blob`.
    Blob {
        /// The `type`.
        mime: Str<'b>,
        /// The contents.
        bytes: &'b [u8],
    },
    /// A `File`.
    File {
        /// The `type`.
        mime: Str<'b>,
        /// The contents.
        bytes: &'b [u8],
        /// The `name`.
        name: Str<'b>,
        /// The `lastModified` time value.
        last_modified: f64,
    },
    /// The object with an earlier object number.
    BackRef(u32),
    /// The object held by the transfer table entry with this index.
    Transfer(u32),
}

impl Record<'_> {
    /// Whether this record creates an object and so takes the next
    /// object number.
    pub fn creates_object(&self) -> bool {
        matches!(
            self,
            Record::Object
                | Record::Array { .. }
                | Record::Map
                | Record::Set
                | Record::Date(_)
                | Record::RegExp { .. }
                | Record::Error(_)
                | Record::BooleanObject(_)
                | Record::NumberObject(_)
                | Record::StringObject(_)
                | Record::ArrayBuffer { .. }
                | Record::ViewBegin(_)
                | Record::Blob { .. }
                | Record::File { .. }
                | Record::Transfer(_)
        )
    }
}
