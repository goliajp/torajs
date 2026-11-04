//! The header at offset 0 of every refcounted heap object, and the tag
//! of a 16-byte `Array<Any>` slot.

use core::mem::{align_of, offset_of, size_of};

use crate::{
    COLOR_MASK, Color, FLAG_ARR_ANY, FLAG_BUFFERED, FLAG_FROZEN, FLAG_SPLIT_BLOCK,
    FLAG_STATIC_LITERAL, Tag,
};

/// 8-byte aligned header at offset 0 of every refcounted heap object:
/// `refcount: u32 @0, type_tag: u16 @4, flags: u16 @6`.
///
/// The fields are public because the layout is the contract: compiled
/// code and every per-type cell struct address them directly. Prefer
/// the methods for the flag bits, which encode the bit positions once.
#[repr(C, align(8))]
#[derive(Debug)]
pub struct HeapHeader {
    /// Reference count. A static literal keeps it fixed.
    pub refcount: u32,
    /// A [`Tag`] discriminant.
    pub type_tag: u16,
    /// Header flag bits; see [`crate::flags`] for the occupancy map.
    pub flags: u16,
}

const _: () = assert!(size_of::<HeapHeader>() == 8);
const _: () = assert!(align_of::<HeapHeader>() == 8);
const _: () = assert!(offset_of!(HeapHeader, refcount) == 0);
const _: () = assert!(offset_of!(HeapHeader, type_tag) == 4);
const _: () = assert!(offset_of!(HeapHeader, flags) == 6);

/// Size of [`HeapHeader`] in bytes; the first payload byte of every
/// cell is at this offset.
pub const HEAP_HEADER_SIZE: usize = size_of::<HeapHeader>();

/// Byte offset of [`HeapHeader::type_tag`] from the start of a cell.
pub const HEADER_TAG_OFF: usize = offset_of!(HeapHeader, type_tag);

/// Byte offset of [`HeapHeader::flags`] from the start of a cell.
pub const HEADER_FLAGS_OFF: usize = offset_of!(HeapHeader, flags);

impl HeapHeader {
    /// New header with refcount 1, the given tag and no flags.
    #[inline]
    pub const fn new(tag: Tag) -> Self {
        Self {
            refcount: 1,
            type_tag: tag as u16,
            flags: 0,
        }
    }

    /// Write a new [`Tag`].
    #[inline]
    pub fn set_tag(&mut self, tag: Tag) {
        self.type_tag = tag as u16;
    }

    /// True iff [`FLAG_STATIC_LITERAL`] is set: refcount operations
    /// leave this header alone.
    #[inline]
    pub fn is_static_literal(&self) -> bool {
        self.flags & FLAG_STATIC_LITERAL != 0
    }

    /// True iff [`FLAG_FROZEN`] is set (`Object.freeze`).
    #[inline]
    pub fn is_frozen(&self) -> bool {
        self.flags & FLAG_FROZEN != 0
    }

    /// True iff [`FLAG_BUFFERED`] is set: the object is already in the
    /// cycle collector's root buffer.
    #[inline]
    pub fn is_buffered(&self) -> bool {
        self.flags & FLAG_BUFFERED != 0
    }

    /// True iff [`FLAG_ARR_ANY`] is set: an `Array<Any>` cell. Only
    /// meaningful on `Tag::Arr` headers.
    #[inline]
    pub fn is_arr_any(&self) -> bool {
        self.flags & FLAG_ARR_ANY != 0
    }

    /// True iff [`FLAG_SPLIT_BLOCK`] is set: one allocation holding the
    /// array of a string split and its inline substring views.
    #[inline]
    pub fn is_split_block(&self) -> bool {
        self.flags & FLAG_SPLIT_BLOCK != 0
    }

    /// Set or clear [`FLAG_BUFFERED`], leaving every other bit.
    #[inline]
    pub fn set_buffered(&mut self, on: bool) {
        if on {
            self.flags |= FLAG_BUFFERED;
        } else {
            self.flags &= !FLAG_BUFFERED;
        }
    }

    /// Write a new cycle-collector [`Color`], leaving every other bit.
    #[inline]
    pub fn set_color(&mut self, c: Color) {
        self.flags = (self.flags & !COLOR_MASK) | (c as u16);
    }
}

/// Tag for the 16-byte `Array<Any>` slot `{ tag: u64, value: u64 }`.
/// Orthogonal to [`HeapHeader::type_tag`]: a [`AnySlotTag::Heap`] slot
/// holds a pointer whose type is read from the pointee's header.
#[repr(u64)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnySlotTag {
    /// `null`.
    Null = 0,
    /// `boolean`.
    Bool = 1,
    /// `int64` (inline value).
    I64 = 2,
    /// `float64` (inline value, bitcast).
    F64 = 3,
    /// Pointer to a heap object.
    Heap = 4,
    /// `undefined` (distinct from `null`).
    Undef = 5,
}

/// Tag word a property lookup answers for an accessor property: one past
/// [`AnySlotTag::Undef`], in the same channel as the [`AnySlotTag`] tags
/// it otherwise answers with. The value word beside it is then the
/// accessor-pair cell, or 0 when the accessor is not backed by such a
/// cell; never a property value. No `Array<Any>` slot holds
/// this tag and no NaN-boxed value decodes to it.
pub const ANY_ACCESSOR_TAG: u64 = AnySlotTag::Undef as u64 + 1;
