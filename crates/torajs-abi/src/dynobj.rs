//! The dynamic-property object: an insertion-ordered dictionary (the
//! CPython 3.7 dict shape) split into an address-stable header cell and
//! a store block that resize swaps out.
//!
//! ```text
//! header cell (32 B)
//!   0  heap header
//!   8  count       u32  live entries
//!  12  cap         u32  hash-index slots (power of two)
//!  16  entries_len u32  dense entries used, holes included
//!  20  entries_cap u32  dense capacity, cap * 7/8
//!  24  store       ptr  the index + entries block
//!
//! store block (store_bytes(cap))
//!  0      index[cap]          u32: IDX_EMPTY / IDX_TOMBSTONE / entry index
//!  4*cap  entries[entries_cap] { key_ptr_tagged: u64, value: AnyValue }
//! ```
//!
//! `key_ptr_tagged` holds the 8-aligned key cell (a string or a symbol)
//! in its high 61 bits and the `writable` / `enumerable` /
//! `configurable` attributes in bits 0-2.

use crate::HEAP_HEADER_SIZE;

/// Header-cell size: heap header, four `u32` counters, store pointer.
pub const DYNOBJ_HEADER_BYTES: usize = 32;

/// Offset of the `store` pointer in the header cell.
pub const DYNOBJ_STORE_OFF: usize = 24;

/// Size of one dense entry: tagged key word and value word.
pub const DYNOBJ_ENTRY_SIZE: usize = 16;

/// Hash-index slot count a fresh object starts with (a power of two).
pub const DYNOBJ_INITIAL_CAP: u32 = 8;

/// Offset of the `count` u32 in the header cell.
pub const DYNOBJ_COUNT_OFF: usize = HEAP_HEADER_SIZE;

/// Offset of the `cap` u32 in the header cell.
pub const DYNOBJ_CAP_OFF: usize = HEAP_HEADER_SIZE + 4;

/// Offset of the `entries_len` u32 in the header cell.
pub const DYNOBJ_ENTRIES_LEN_OFF: usize = HEAP_HEADER_SIZE + 8;

/// Offset of the `entries_cap` u32 in the header cell.
pub const DYNOBJ_ENTRIES_CAP_OFF: usize = HEAP_HEADER_SIZE + 12;

/// Hash-index slot never used. All ones, so a fresh index is one
/// `0xFF` fill.
pub const IDX_EMPTY: u32 = 0xFFFF_FFFF;

/// Hash-index slot whose entry was deleted; probes walk past it.
pub const IDX_TOMBSTONE: u32 = 0xFFFF_FFFE;

/// `key_ptr_tagged` of a deleted dense entry (a hole).
pub const DYNOBJ_KEY_HOLE: u64 = 0;

/// Mask of the key-cell pointer in `key_ptr_tagged`.
pub const BUCKET_KEY_PTR_MASK: u64 = !0x7u64;

/// Mask of the three attribute bits in `key_ptr_tagged`.
pub const BUCKET_FLAGS_MASK: u64 = 0x7;

/// `writable` attribute, bit 0 of `key_ptr_tagged`.
pub const BUCKET_FLAG_WRITABLE: u64 = 1 << 0;
/// `enumerable` attribute, bit 1 of `key_ptr_tagged`.
pub const BUCKET_FLAG_ENUMERABLE: u64 = 1 << 1;
/// `configurable` attribute, bit 2 of `key_ptr_tagged`.
pub const BUCKET_FLAG_CONFIGURABLE: u64 = 1 << 2;

/// All three attributes set: what `CreateDataProperty` (§10.1.6.2)
/// gives a property.
pub const BUCKET_FLAGS_DEFAULT: u64 =
    BUCKET_FLAG_WRITABLE | BUCKET_FLAG_ENUMERABLE | BUCKET_FLAG_CONFIGURABLE;

/// Value word of a shadow entry's deleted slot: `0x1A`. Bit 4 is used
/// by no NaN-box encoding, so no boxed value collides with it.
pub const DYNOBJ_HOLE_SENTINEL: u64 = 0x1A;

/// Value word of an attribute-only entry beside a declared accessor:
/// `0x12`, the hole sentinel without the undefined bit.
pub const DYNOBJ_ACCESSOR_ATTRS_SENTINEL: u64 = 0x12;

/// Header flag: created with a null prototype.
pub const DYNOBJ_HDR_FLAG_NULL_PROTO: u16 = 1 << 6;

/// Header flag: a [[Prototype]] link entry (the hidden `\0proto` key)
/// was written into this object at some point. Raised by every writer
/// of that entry and never cleared, so a clear bit proves the entry
/// absent and a reader skips the probe; a set bit only says to probe.
/// Bit 1 is free on a dynamic object.
pub const DYNOBJ_HDR_FLAG_PROTO_LINK: u16 = 1 << 1;

/// Header flag raised on the `%Object.prototype%` object when a key is
/// deleted from it: with it clear and `count` equal to
/// [`OBJECT_PROTO_MINT_ENTRIES`], the object holds its minted entries
/// alone. Bit 7 is free on a dynamic object.
pub const DYNOBJ_HDR_FLAG_KEY_DELETED: u16 = 1 << 7;

/// Header flag: not extensible; the same bit as
/// [`crate::FLAG_NON_EXTENSIBLE`].
pub const DYNOBJ_HDR_FLAG_NON_EXTENSIBLE: u16 = 1 << 8;

/// Header flag: a class-constructor object; the same bit as
/// [`crate::FLAG_DYNOBJ_CLASS_CTOR`].
pub const DYNOBJ_HDR_FLAG_CLASS_CTOR: u16 = 1 << 10;

/// Header flag: a module namespace object (§10.4.6); the same bit as
/// [`crate::FLAG_DYNOBJ_MODULE_NS`].
pub const DYNOBJ_HDR_FLAG_MODULE_NS: u16 = 1 << 12;

/// `Tag::DynObj` cell that is a class prototype no user write has
/// reached since its class was wired, in a program whose writes can
/// reach one. Raised by `__torajs_class_watch` (torajs-meta), which the
/// prologue calls beside each prototype register and unit-class
/// wiring; the prologue's own defines (`__torajs_dynobj_define_plain`)
/// leave it alone. The first user write, define or delete on the cell
/// (torajs-dynobj's set / define / delete kernels, through torajs-rc's
/// user note) reports the cell to torajs-meta, which raises the bits of
/// the classes it changes in the class-touched table
/// (`dynobj::CLASS_TOUCHED_*`), and clears this bit: a raised table bit
/// is never cleared, so one report per cell suffices. Bit 3 is
/// Tag::DynObj-private (disjoint-by-tag reuse of Tag::Arr's
/// [`crate::FLAG_ARR_ANY`] / Tag::Closure's [`crate::FLAG_FN_GENERATOR`]).
pub const DYNOBJ_HDR_FLAG_CLASS_WATCH: u16 = 1 << 3;

const _: () = assert!(DYNOBJ_HDR_FLAG_NON_EXTENSIBLE == crate::FLAG_NON_EXTENSIBLE);
const _: () = assert!(DYNOBJ_HDR_FLAG_CLASS_CTOR == crate::FLAG_DYNOBJ_CLASS_CTOR);
const _: () = assert!(DYNOBJ_HDR_FLAG_MODULE_NS == crate::FLAG_DYNOBJ_MODULE_NS);

/// Slots of the class-touched table (`__torajs_class_touched`, torajs-rc
/// `class_touched`): one per class tag below [`CLASS_TOUCHED_ANY`], and
/// that last slot for every tag at or past it.
pub const CLASS_TOUCHED_LEN: usize = 257;
/// The slot a tag with no slot of its own reads: raised whenever any
/// slot is.
pub const CLASS_TOUCHED_ANY: usize = CLASS_TOUCHED_LEN - 1;
/// Bit of a class-touched slot: a user write reached the class's
/// prototype, or the prototype of a class on its prototype chain or
/// below it, so a method of the class may no longer be what the class
/// declared.
pub const CLASS_TOUCHED_PROTO: u32 = 1 << 0;

/// Entries `%Object.prototype%` holds once minted: the Annex B
/// `__proto__` accessor and nothing else.
pub const OBJECT_PROTO_MINT_ENTRIES: u32 = 1;

/// Descriptor `writable` value, bit 0 of the define flags word.
pub const DEFINE_FLAG_WRITABLE: u64 = 1 << 0;
/// Descriptor `enumerable` value, bit 1.
pub const DEFINE_FLAG_ENUMERABLE: u64 = 1 << 1;
/// Descriptor `configurable` value, bit 2.
pub const DEFINE_FLAG_CONFIGURABLE: u64 = 1 << 2;
/// The descriptor has a `writable` field (bit 3); absent and false are
/// different (§10.1.6.3).
pub const DEFINE_PRESENT_WRITABLE: u64 = 1 << 3;
/// The descriptor has an `enumerable` field (bit 4).
pub const DEFINE_PRESENT_ENUMERABLE: u64 = 1 << 4;
/// The descriptor has a `configurable` field (bit 5).
pub const DEFINE_PRESENT_CONFIGURABLE: u64 = 1 << 5;
/// The descriptor has a `value` field (bit 6).
pub const DEFINE_PRESENT_VALUE: u64 = 1 << 6;
/// The descriptor has a `get` field (bit 7).
pub const DEFINE_PRESENT_GET: u64 = 1 << 7;
/// The descriptor has a `set` field (bit 8).
pub const DEFINE_PRESENT_SET: u64 = 1 << 8;

/// Global-cell kind word, bit 8: no compiled write names the binding,
/// so its property attributes are the whole truth about writes.
pub const KIND_FLAG_WRITERLESS: u64 = 1 << 8;

/// Global-cell kind word, bit 9: a `var` binding, which reads
/// `undefined` until its initialization flag is set (§16.2.1.6.4), not
/// a dead zone.
pub const KIND_FLAG_UNDEF_UNTIL_INIT: u64 = 1 << 9;

/// Global-cell kind word, bit 10: an entry that may give up its cell
/// for a plain value when a redefine asks for what the cell cannot
/// honour (a class's static field; a `var` binding refuses instead).
pub const KIND_FLAG_DETACHABLE: u64 = 1 << 10;

/// Dense capacity for a hash index of `cap` slots: `cap * 7/8`, so at
/// least `cap / 8` index slots stay empty and every probe ends.
#[inline]
pub const fn entries_cap_for(cap: u32) -> u32 {
    cap - cap / 8
}

/// Store-block size for a hash index of `cap` slots.
#[inline]
pub const fn store_bytes(cap: u32) -> usize {
    cap as usize * 4 + entries_cap_for(cap) as usize * DYNOBJ_ENTRY_SIZE
}
