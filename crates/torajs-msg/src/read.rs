//! Reading records back, with every length and index checked.

use core::fmt;

use crate::record::{
    ENC_LATIN1, ENC_UTF16, ErrorKind, ErrorRecord, Limbs, Record, Str, ViewKind, ViewLength, tag,
};

/// Why the bytes do not parse as records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// The input ends inside a record.
    Truncated {
        /// The offset of the record that is cut short.
        at: usize,
    },
    /// The records create more objects than an object number can name.
    TooManyObjects {
        /// The offset of the record that would take the next number.
        at: usize,
    },
    /// A byte that is not a tag stands where a record starts.
    UnknownTag {
        /// The offset of the byte.
        at: usize,
        /// The byte.
        tag: u8,
    },
    /// A field holds a value outside its range: a string encoding, a
    /// flag byte, an error or view kind, a maximum byte length below
    /// the byte length.
    BadField {
        /// The offset of the record holding the field.
        at: usize,
    },
    /// A back reference names an object number not yet assigned.
    BadBackRef {
        /// The offset of the record.
        at: usize,
    },
    /// A transfer reference names an entry the message does not have.
    BadTransfer {
        /// The offset of the record.
        at: usize,
    },
    /// A transfer entry index is out of range, names a port already
    /// taken, or holds an unknown kind.
    BadEntry {
        /// The index of the entry.
        index: u32,
    },
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Truncated { at } => write!(f, "record at {at} is truncated"),
            ReadError::TooManyObjects { at } => {
                write!(f, "record at {at} exceeds the object number range")
            }
            ReadError::UnknownTag { at, tag } => write!(f, "unknown tag {tag} at {at}"),
            ReadError::BadField { at } => write!(f, "record at {at} has a field out of range"),
            ReadError::BadBackRef { at } => write!(f, "record at {at} refers to a later object"),
            ReadError::BadTransfer { at } => write!(f, "record at {at} refers to a missing entry"),
            ReadError::BadEntry { index } => write!(f, "transfer entry {index} is unavailable"),
        }
    }
}

/// Pulls records off a byte slice one at a time.
///
/// The reader checks each record on its own: the tag, every length
/// against the remaining input, every enumerated field, and back and
/// transfer references against the objects seen so far and the entry
/// count. It does not check how records nest; a deserializer that meets
/// a record it did not expect reports that itself.
#[derive(Clone, Debug)]
pub struct Reader<'b> {
    bytes: &'b [u8],
    pos: usize,
    /// Start of the record being parsed, for error offsets.
    start: usize,
    objects: u32,
    entries: u32,
}

impl<'b> Reader<'b> {
    /// Reads `bytes`, whose transfer references may name entries below
    /// `entries`.
    pub fn new(bytes: &'b [u8], entries: u32) -> Reader<'b> {
        Reader {
            bytes,
            pos: 0,
            start: 0,
            objects: 0,
            entries,
        }
    }

    /// The offset of the next record.
    pub fn position(&self) -> usize {
        self.pos
    }

    /// The number of object numbers assigned so far.
    pub fn objects(&self) -> u32 {
        self.objects
    }

    /// The next record, or `None` exactly at the end of the input.
    #[allow(clippy::should_implement_trait)] // fallible, so not `Iterator::next`
    pub fn next(&mut self) -> Result<Option<Record<'b>>, ReadError> {
        if self.pos == self.bytes.len() {
            return Ok(None);
        }
        self.start = self.pos;
        let rec = self.record()?;
        if rec.creates_object() {
            // the input is not bounded by the 4 GiB a writer allows
            self.objects = self
                .objects
                .checked_add(1)
                .ok_or(ReadError::TooManyObjects { at: self.start })?;
        }
        Ok(Some(rec))
    }

    fn take(&mut self, n: usize) -> Result<&'b [u8], ReadError> {
        let truncated = ReadError::Truncated { at: self.start };
        let end = self.pos.checked_add(n).ok_or(truncated)?;
        let s = self.bytes.get(self.pos..end).ok_or(truncated)?;
        self.pos = end;
        Ok(s)
    }

    fn bad(&self) -> ReadError {
        ReadError::BadField { at: self.start }
    }

    fn u8(&mut self) -> Result<u8, ReadError> {
        Ok(self.take(1)?[0])
    }

    fn flag(&mut self) -> Result<bool, ReadError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(self.bad()),
        }
    }

    fn u32(&mut self) -> Result<u32, ReadError> {
        let b = self.take(4)?;
        Ok(u32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64, ReadError> {
        let b = self.take(8)?;
        Ok(u64::from_ne_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn f64(&mut self) -> Result<f64, ReadError> {
        Ok(f64::from_bits(self.u64()?))
    }

    /// `count * size` bytes, with the product checked.
    fn take_n(&mut self, count: u64, size: usize) -> Result<&'b [u8], ReadError> {
        let truncated = ReadError::Truncated { at: self.start };
        let n = usize::try_from(count).map_err(|_| truncated)?;
        self.take(n.checked_mul(size).ok_or(truncated)?)
    }

    fn str(&mut self) -> Result<Str<'b>, ReadError> {
        let enc = self.u8()?;
        let len = self.u32()? as u64;
        match enc {
            ENC_LATIN1 => Ok(Str::Latin1(self.take_n(len, 1)?)),
            ENC_UTF16 => Ok(Str::Utf16(self.take_n(len, 2)?)),
            _ => Err(self.bad()),
        }
    }

    fn opt_str(&mut self) -> Result<Option<Str<'b>>, ReadError> {
        Ok(if self.flag()? {
            Some(self.str()?)
        } else {
            None
        })
    }

    fn bytes(&mut self) -> Result<&'b [u8], ReadError> {
        let n = self.u64()?;
        self.take_n(n, 1)
    }

    fn record(&mut self) -> Result<Record<'b>, ReadError> {
        let t = self.u8()?;
        Ok(match t {
            tag::UNDEFINED => Record::Undefined,
            tag::NULL => Record::Null,
            tag::TRUE => Record::Bool(true),
            tag::FALSE => Record::Bool(false),
            tag::NUMBER => Record::Number(self.f64()?),
            tag::BIGINT => {
                let negative = self.flag()?;
                let n = self.u32()? as u64;
                Record::BigInt {
                    negative,
                    limbs: Limbs(self.take_n(n, 8)?),
                }
            }
            tag::STRING => Record::String(self.str()?),
            tag::OBJECT => Record::Object,
            tag::ARRAY => Record::Array {
                length: self.u32()?,
            },
            tag::ARRAY_INDEX => Record::ArrayIndex(self.u32()?),
            tag::MAP => Record::Map,
            tag::SET => Record::Set,
            tag::END => Record::End,
            tag::DATE => Record::Date(self.f64()?),
            tag::REGEXP => Record::RegExp {
                source: self.str()?,
                flags: self.str()?,
            },
            tag::ERROR => Record::Error(self.error()?),
            tag::BOOLEAN_OBJECT => Record::BooleanObject(self.flag()?),
            tag::NUMBER_OBJECT => Record::NumberObject(self.f64()?),
            tag::STRING_OBJECT => Record::StringObject(self.str()?),
            tag::ARRAY_BUFFER => self.array_buffer()?,
            tag::VIEW_BEGIN => {
                let k = self.u8()?;
                Record::ViewBegin(ViewKind::from_u8(k).ok_or(self.bad())?)
            }
            tag::VIEW_END => {
                let byte_offset = self.u64()?;
                let length = if self.flag()? {
                    ViewLength::Tracking
                } else {
                    ViewLength::Fixed(self.u64()?)
                };
                Record::ViewEnd {
                    byte_offset,
                    length,
                }
            }
            tag::BLOB => Record::Blob {
                mime: self.str()?,
                bytes: self.bytes()?,
            },
            tag::FILE => Record::File {
                mime: self.str()?,
                bytes: self.bytes()?,
                name: self.str()?,
                last_modified: self.f64()?,
            },
            tag::BACK_REF => {
                let id = self.u32()?;
                if id >= self.objects {
                    return Err(ReadError::BadBackRef { at: self.start });
                }
                Record::BackRef(id)
            }
            tag::TRANSFER => {
                let index = self.u32()?;
                if index >= self.entries {
                    return Err(ReadError::BadTransfer { at: self.start });
                }
                Record::Transfer(index)
            }
            _ => {
                return Err(ReadError::UnknownTag {
                    at: self.start,
                    tag: t,
                });
            }
        })
    }

    fn error(&mut self) -> Result<ErrorRecord<'b>, ReadError> {
        let k = self.u8()?;
        let kind = ErrorKind::from_u8(k).ok_or(self.bad())?;
        let dom_name = if kind == ErrorKind::DomException {
            Some(self.str()?)
        } else {
            None
        };
        Ok(ErrorRecord {
            kind,
            dom_name,
            message: self.opt_str()?,
            stack: self.opt_str()?,
        })
    }

    fn array_buffer(&mut self) -> Result<Record<'b>, ReadError> {
        let len = self.u64()?;
        let max_byte_length = if self.flag()? {
            let m = self.u64()?;
            if m < len {
                return Err(self.bad());
            }
            Some(m)
        } else {
            None
        };
        Ok(Record::ArrayBuffer {
            bytes: self.take_n(len, 1)?,
            max_byte_length,
        })
    }
}
