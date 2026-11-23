//! Writing records into arena memory.

use core::fmt;

use crate::arena::{AllocError, Arena};
use crate::buf::Buf;
use crate::record::{ENC_LATIN1, ENC_UTF16, ErrorKind, Str, ViewKind, ViewLength, tag};

/// Why a value could not be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteError {
    /// The arena could not provide a block.
    Alloc,
    /// The records would exceed 4 GiB, or one length does not fit its
    /// field.
    TooLarge,
    /// A maximum byte length is below the byte length.
    MaxBelowLength,
    /// A back reference names an object number not yet assigned.
    BadBackRef,
    /// A transfer reference names an entry that does not exist.
    BadTransfer,
    /// A UTF-16 string has an odd number of bytes.
    OddUtf16,
}

impl From<AllocError> for WriteError {
    fn from(_: AllocError) -> WriteError {
        WriteError::Alloc
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            WriteError::Alloc => "the arena could not provide a block",
            WriteError::TooLarge => "the serialized value is too large",
            WriteError::MaxBelowLength => "maximum byte length below the byte length",
            WriteError::BadBackRef => "back reference to an unassigned object number",
            WriteError::BadTransfer => "transfer reference to a missing entry",
            WriteError::OddUtf16 => "UTF-16 string with an odd number of bytes",
        })
    }
}

/// Writes records, growing its arena block by doubling.
///
/// Methods for records that create an object return the object number
/// they took (see [`record`](crate::record)).
pub struct Writer<'a, A: Arena> {
    pub(crate) buf: Buf<'a, A>,
    /// Where the records start: zero for a bare writer, the header size
    /// inside a message.
    pub(crate) base: usize,
    objects: u32,
    /// The number of transfer entries a [`Writer::transfer`] may name;
    /// unchecked for a bare writer.
    pub(crate) entries: Option<u32>,
}

impl<A: Arena> fmt::Debug for Writer<'_, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Writer")
            .field("len", &self.len())
            .field("objects", &self.objects)
            .finish_non_exhaustive()
    }
}

impl<'a, A: Arena> Writer<'a, A> {
    /// Starts an empty sequence of records.
    pub fn new(arena: &'a A) -> Result<Self, WriteError> {
        Self::with_base(arena, 0)
    }

    pub(crate) fn with_base(arena: &'a A, base: usize) -> Result<Self, WriteError> {
        let mut buf = Buf::new(arena, 0)?;
        buf.zeros(base)?;
        Ok(Writer {
            buf,
            base,
            objects: 0,
            entries: None,
        })
    }

    /// The number of record bytes written so far.
    pub fn len(&self) -> usize {
        self.buf.len() - self.base
    }

    /// Whether nothing has been written.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The records written so far.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf.as_slice()[self.base..]
    }

    fn put(&mut self, bytes: &[u8]) -> Result<(), WriteError> {
        if self.len() + bytes.len() > u32::MAX as usize {
            return Err(WriteError::TooLarge);
        }
        self.buf.push(bytes)?;
        Ok(())
    }

    fn u8(&mut self, b: u8) -> Result<(), WriteError> {
        self.put(&[b])
    }

    fn u32(&mut self, v: u32) -> Result<(), WriteError> {
        self.put(&v.to_ne_bytes())
    }

    fn u64(&mut self, v: u64) -> Result<(), WriteError> {
        self.put(&v.to_ne_bytes())
    }

    fn f64(&mut self, v: f64) -> Result<(), WriteError> {
        self.u64(v.to_bits())
    }

    fn len32(n: usize) -> Result<u32, WriteError> {
        u32::try_from(n).map_err(|_| WriteError::TooLarge)
    }

    fn str_payload(&mut self, s: Str<'_>) -> Result<(), WriteError> {
        let (enc, bytes) = match s {
            Str::Latin1(b) => (ENC_LATIN1, b),
            Str::Utf16(b) => (ENC_UTF16, b),
        };
        if enc == ENC_UTF16 && bytes.len() % 2 != 0 {
            return Err(WriteError::OddUtf16);
        }
        self.u8(enc)?;
        self.u32(Self::len32(s.len())?)?;
        self.put(bytes)
    }

    fn opt_str(&mut self, s: Option<Str<'_>>) -> Result<(), WriteError> {
        match s {
            None => self.u8(0),
            Some(s) => {
                self.u8(1)?;
                self.str_payload(s)
            }
        }
    }

    fn bytes_payload(&mut self, bytes: &[u8]) -> Result<(), WriteError> {
        self.u64(bytes.len() as u64)?;
        self.put(bytes)
    }

    fn object(&mut self) -> u32 {
        let id = self.objects;
        self.objects += 1;
        id
    }

    /// The number of object numbers assigned so far.
    pub fn objects(&self) -> u32 {
        self.objects
    }

    /// Writes `undefined`.
    pub fn undefined(&mut self) -> Result<(), WriteError> {
        self.u8(tag::UNDEFINED)
    }

    /// Writes `null`.
    pub fn null(&mut self) -> Result<(), WriteError> {
        self.u8(tag::NULL)
    }

    /// Writes a boolean primitive.
    pub fn boolean(&mut self, b: bool) -> Result<(), WriteError> {
        self.u8(if b { tag::TRUE } else { tag::FALSE })
    }

    /// Writes a number primitive.
    pub fn number(&mut self, v: f64) -> Result<(), WriteError> {
        self.u8(tag::NUMBER)?;
        self.f64(v)
    }

    /// Writes a BigInt primitive from its sign and magnitude limbs,
    /// least significant first.
    pub fn bigint(&mut self, negative: bool, limbs: &[u64]) -> Result<(), WriteError> {
        self.u8(tag::BIGINT)?;
        self.u8(negative as u8)?;
        self.u32(Self::len32(limbs.len())?)?;
        for l in limbs {
            self.u64(*l)?;
        }
        Ok(())
    }

    /// Writes a string primitive or a container key.
    pub fn string(&mut self, s: Str<'_>) -> Result<(), WriteError> {
        self.u8(tag::STRING)?;
        self.str_payload(s)
    }

    /// Starts a plain object.
    pub fn object_begin(&mut self) -> Result<u32, WriteError> {
        self.u8(tag::OBJECT)?;
        Ok(self.object())
    }

    /// Starts an array with the given `length`.
    pub fn array_begin(&mut self, length: u32) -> Result<u32, WriteError> {
        self.u8(tag::ARRAY)?;
        self.u32(length)?;
        Ok(self.object())
    }

    /// Writes the index of the next array element.
    pub fn array_index(&mut self, index: u32) -> Result<(), WriteError> {
        self.u8(tag::ARRAY_INDEX)?;
        self.u32(index)
    }

    /// Starts a `Map`.
    pub fn map_begin(&mut self) -> Result<u32, WriteError> {
        self.u8(tag::MAP)?;
        Ok(self.object())
    }

    /// Starts a `Set`.
    pub fn set_begin(&mut self) -> Result<u32, WriteError> {
        self.u8(tag::SET)?;
        Ok(self.object())
    }

    /// Closes the innermost object, array, `Map` or `Set`.
    pub fn end(&mut self) -> Result<(), WriteError> {
        self.u8(tag::END)
    }

    /// Writes a `Date`.
    pub fn date(&mut self, time: f64) -> Result<u32, WriteError> {
        self.u8(tag::DATE)?;
        self.f64(time)?;
        Ok(self.object())
    }

    /// Writes a `RegExp`.
    pub fn regexp(&mut self, source: Str<'_>, flags: Str<'_>) -> Result<u32, WriteError> {
        self.u8(tag::REGEXP)?;
        self.str_payload(source)?;
        self.str_payload(flags)?;
        Ok(self.object())
    }

    /// Writes an error. `dom_name` is written only for
    /// [`ErrorKind::DomException`], where it is required.
    pub fn error(
        &mut self,
        kind: ErrorKind,
        dom_name: Str<'_>,
        message: Option<Str<'_>>,
        stack: Option<Str<'_>>,
    ) -> Result<u32, WriteError> {
        self.u8(tag::ERROR)?;
        self.u8(kind as u8)?;
        if kind == ErrorKind::DomException {
            self.str_payload(dom_name)?;
        }
        self.opt_str(message)?;
        self.opt_str(stack)?;
        Ok(self.object())
    }

    /// Writes a `Boolean` wrapper object.
    pub fn boolean_object(&mut self, b: bool) -> Result<u32, WriteError> {
        self.u8(tag::BOOLEAN_OBJECT)?;
        self.u8(b as u8)?;
        Ok(self.object())
    }

    /// Writes a `Number` wrapper object.
    pub fn number_object(&mut self, v: f64) -> Result<u32, WriteError> {
        self.u8(tag::NUMBER_OBJECT)?;
        self.f64(v)?;
        Ok(self.object())
    }

    /// Writes a `String` wrapper object.
    pub fn string_object(&mut self, s: Str<'_>) -> Result<u32, WriteError> {
        self.u8(tag::STRING_OBJECT)?;
        self.str_payload(s)?;
        Ok(self.object())
    }

    /// Writes a copied `ArrayBuffer`.
    pub fn array_buffer(
        &mut self,
        bytes: &[u8],
        max_byte_length: Option<u64>,
    ) -> Result<u32, WriteError> {
        if max_byte_length.is_some_and(|m| m < bytes.len() as u64) {
            return Err(WriteError::MaxBelowLength);
        }
        self.u8(tag::ARRAY_BUFFER)?;
        self.u64(bytes.len() as u64)?;
        match max_byte_length {
            None => self.u8(0)?,
            Some(m) => {
                self.u8(1)?;
                self.u64(m)?;
            }
        }
        self.put(bytes)?;
        Ok(self.object())
    }

    /// Starts a view; write its buffer as the next value, then call
    /// [`Writer::view_end`].
    pub fn view_begin(&mut self, kind: ViewKind) -> Result<u32, WriteError> {
        self.u8(tag::VIEW_BEGIN)?;
        self.u8(kind as u8)?;
        Ok(self.object())
    }

    /// Finishes a view.
    pub fn view_end(&mut self, byte_offset: u64, length: ViewLength) -> Result<(), WriteError> {
        self.u8(tag::VIEW_END)?;
        self.u64(byte_offset)?;
        match length {
            ViewLength::Tracking => self.u8(1),
            ViewLength::Fixed(n) => {
                self.u8(0)?;
                self.u64(n)
            }
        }
    }

    /// Writes a `Blob`.
    pub fn blob(&mut self, mime: Str<'_>, bytes: &[u8]) -> Result<u32, WriteError> {
        self.u8(tag::BLOB)?;
        self.str_payload(mime)?;
        self.bytes_payload(bytes)?;
        Ok(self.object())
    }

    /// Writes a `File`.
    pub fn file(
        &mut self,
        mime: Str<'_>,
        bytes: &[u8],
        name: Str<'_>,
        last_modified: f64,
    ) -> Result<u32, WriteError> {
        self.u8(tag::FILE)?;
        self.str_payload(mime)?;
        self.bytes_payload(bytes)?;
        self.str_payload(name)?;
        self.f64(last_modified)?;
        Ok(self.object())
    }

    /// Refers back to the object with number `id`.
    pub fn back_ref(&mut self, id: u32) -> Result<(), WriteError> {
        if id >= self.objects {
            return Err(WriteError::BadBackRef);
        }
        self.u8(tag::BACK_REF)?;
        self.u32(id)
    }

    /// Refers to the object held by transfer table entry `index`.
    pub fn transfer(&mut self, index: u32) -> Result<u32, WriteError> {
        if self.entries.is_some_and(|n| index >= n) {
            return Err(WriteError::BadTransfer);
        }
        self.u8(tag::TRANSFER)?;
        self.u32(index)?;
        Ok(self.object())
    }

    /// Gives up the records as an arena block.
    pub fn finish(self) -> Result<Records<'a, A>, WriteError> {
        debug_assert_eq!(self.base, 0);
        let arena = self.buf.arena();
        let len = self.buf.len();
        let (ptr, cap) = self.buf.into_exact()?;
        Ok(Records {
            arena,
            ptr,
            len,
            cap,
        })
    }
}

/// Records in an arena block, freed when dropped.
pub struct Records<'a, A: Arena> {
    arena: &'a A,
    ptr: core::ptr::NonNull<u8>,
    len: usize,
    cap: usize,
}

impl<A: Arena> fmt::Debug for Records<'_, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Records")
            .field("len", &self.len)
            .finish_non_exhaustive()
    }
}

impl<A: Arena> Records<'_, A> {
    /// The record bytes.
    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: the block holds `len` written bytes and is owned.
        unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }
}

impl<A: Arena> Drop for Records<'_, A> {
    fn drop(&mut self) {
        // SAFETY: the block came from this arena with this layout.
        unsafe {
            self.arena
                .dealloc(self.ptr.as_ptr(), crate::buf::layout(self.cap))
        };
    }
}
