//! DynObj heap-block layout constants.
//!
//! Compact insertion-ordered dict — the CPython 3.7 dict / V8
//! property-bag shape: a **dense entry array** appended in insertion
//! order plus a power-of-2 **hash index** mapping probe slots to entry
//! indices. JS property insertion order is observable semantics
//! (property printing / `Object.keys` / `for-in` share this root), so
//! a bare linear-probe table cannot back a dynobj.
//!
//! Two blocks (RFC 20260809-dynobj-store-split). The **header cell**
//! is a fixed 32-byte allocation whose address never changes for the
//! object's lifetime — identity, refcount, every owner's pointer, the
//! cycle collector's buffer and weak references all stay stable across
//! growth. The **store** is an independent allocation holding the hash
//! index + dense entries; [`crate::resize`] swaps it out wholesale
//! (CPython's `ma_keys` / V8's properties backing store shape). The
//! previous single-block layout made resize relocate the header, which
//! split identity across owners and left every non-updated owner on a
//! freed block (multi-owner UAF).
//!
//! ```text
//! header cell (32B, address-stable)
//! offset  | size | field
//! --------|------|------
//!   0     |  8B  | universal heap header (refcount + type_tag + flags)
//!   8     |  4B  | count       (u32) — # of live entries (holes excluded)
//!  12     |  4B  | cap         (u32) — hash-index slot count (power of 2)
//!  16     |  4B  | entries_len (u32) — dense-array used length (holes included)
//!  20     |  4B  | entries_cap (u32) — dense-array capacity = cap * 7/8
//!  24     |  8B  | store       (*mut u8) — the index+entries block
//!
//! store block (store_bytes(cap), swapped on resize)
//! offset  | size    | field
//! --------|---------|------
//!   0     |  4×cap  | index[cap] (u32) — IDX_EMPTY / IDX_TOMBSTONE / entry idx
//!  4×cap  | 16×ecap | entries[entries_cap] — { key_ptr_tagged, value_anyv }
//! ```
//!
//! Deletion: the index slot becomes [`IDX_TOMBSTONE`] (probe walks
//! past) and the dense entry becomes a **hole** (`key_ptr_tagged = 0`,
//! skipped by iteration / drop / compact). Holes are reclaimed when
//! the dense array fills and [`crate::resize`] compacts. Re-inserting
//! a deleted key appends a fresh entry at the tail — exactly the JS
//! "delete then set moves the key to the end" order semantics.
//!
//! ## Entry key-ptr low-bit flag tagging (Step 7e-B)
//!
//! `key_ptr_tagged: u64` packs the key-cell pointer (8-aligned ⇒ low 3
//! bits free) with the spec §6.2.5 PropertyDescriptor `writable` /
//! `enumerable` / `configurable` flags in bits 0/1/2. The high 61 bits
//! hold the real key pointer (mask `!0x7`). This is the JSC / V8
//! hidden-class style for compact descriptor storage; same pedigree as
//! Swift Class isa + V8 Maps.
//!
//! ## Key domain — Str *or* Symbol cell
//!
//! §6.1.7 makes a property key either a String or a Symbol, and both
//! are 8-aligned heap cells here, so one slot backs both: the
//! **pointed-to cell's own `type_tag`** discriminates
//! ([`crate::probe::key_is_symbol`]). String keys hash by content and
//! compare by content; symbol keys hash by pointer and compare by
//! pointer identity — a Symbol's identity *is* its cell (§20.4, each
//! `Symbol(desc)` allocates fresh, description is not identity).
//! Cross-kind keys never compare equal.
//!
//! §10.1.11.1 OrdinaryOwnPropertyKeys orders own keys in three
//! buckets — array indices ascending, then strings in insertion
//! order, then symbols in insertion order.
//! [`crate::iter::__torajs_dynobj_iter_order`] materializes the first
//! two (every user-visible string-key surface reads it) and
//! [`crate::iter::__torajs_dynobj_iter_symbol_order`] the third.
//!
//! ## Entry value field
//!
//! `value_anyv: u64` is a NaN-box [`torajs_anyvalue::AnyValue`] encoding
//! the slot's `(tag, value)` pair as a single 64-bit immediate. Cells
//! (heap pointers) are stored verbatim; immediates (int32 / double /
//! bool / null / undef) are NaN-encoded per the AnyValue ABI. Decode
//! and encode through [`crate::nanbox`].

// The cell layout, attribute bits and define-flags word are defined in
// torajs-abi, shared with the compiler.
pub use torajs_abi::HEAP_HEADER_SIZE;
pub use torajs_abi::dynobj::{
    BUCKET_FLAG_CONFIGURABLE, BUCKET_FLAG_ENUMERABLE, BUCKET_FLAG_WRITABLE, BUCKET_FLAGS_DEFAULT,
    BUCKET_FLAGS_MASK, BUCKET_KEY_PTR_MASK, DEFINE_FLAG_CONFIGURABLE, DEFINE_FLAG_ENUMERABLE,
    DEFINE_FLAG_WRITABLE, DEFINE_PRESENT_CONFIGURABLE, DEFINE_PRESENT_ENUMERABLE,
    DEFINE_PRESENT_GET, DEFINE_PRESENT_SET, DEFINE_PRESENT_VALUE, DEFINE_PRESENT_WRITABLE,
    DYNOBJ_ACCESSOR_ATTRS_SENTINEL, DYNOBJ_CAP_OFF, DYNOBJ_COUNT_OFF, DYNOBJ_ENTRIES_CAP_OFF,
    DYNOBJ_ENTRIES_LEN_OFF, DYNOBJ_ENTRY_SIZE, DYNOBJ_HDR_FLAG_CLASS_CTOR,
    DYNOBJ_HDR_FLAG_MODULE_NS, DYNOBJ_HDR_FLAG_NON_EXTENSIBLE, DYNOBJ_HDR_FLAG_NULL_PROTO,
    DYNOBJ_HDR_FLAG_PROTO_LINK, DYNOBJ_HEADER_BYTES, DYNOBJ_HOLE_SENTINEL, DYNOBJ_INITIAL_CAP,
    DYNOBJ_KEY_HOLE, DYNOBJ_STORE_OFF, IDX_EMPTY, IDX_TOMBSTONE, entries_cap_for, store_bytes,
};
pub use torajs_abi::str::{STR_DATA_OFF, STR_LEN_OFF};

/// `type_tag` value for DynObj heap blocks (matches
/// `torajs_rc::Tag::DynObj` = 14).
pub const TAG_DYNOBJ: u16 = torajs_abi::Tag::DynObj as u16;

/// `type_tag` mirror for Proxy heap cells (`torajs_rc::Tag::Proxy`
/// = 26) — §10.5.6 answers through the proxy's own kernel.
pub const TAG_PROXY: u16 = torajs_abi::Tag::Proxy as u16;

/// `type_tag` mirror for Arr heap cells (`torajs_rc::Tag::Arr` = 2) —
/// the define/descriptor paths dispatch per receiver shape.
pub const TAG_ARR_HDR: u16 = torajs_abi::Tag::Arr as u16;

/// `type_tag` mirror for Closure heap cells (`torajs_rc::Tag::Closure`
/// = 3). A Closure's expando props dynobj lives at +24
/// (`CLOSURE_PROPS_OFF` mirror — same slot Arr uses).
pub const TAG_CLOSURE_HDR: u16 = torajs_abi::Tag::Closure as u16;

/// `type_tag` mirror for Symbol key cells (`torajs_rc::Tag::Symbol`
/// = 7, `torajs_str::symbol::TAG_SYMBOL`). A property key is either a
/// Str cell or a Symbol cell (§6.1.7 property-key domain); the key
/// slot stores the pointer either way and the pointed-to cell's own
/// `type_tag` is the discriminator — see [`crate::probe::key_is_symbol`].
pub const TAG_SYMBOL_KEY: u16 = torajs_abi::Tag::Symbol as u16;

/// `type_tag` mirror for Obj (static-layout class instance / typed
/// property bag = `torajs_rc::Tag::Obj` = 1). Used by
/// `define_all`'s desc gate so an ObjectLit-shaped desc value
/// (`{value: {}, enumerable: true}`) clears the same accept path as
/// DynObj / Arr / Closure receivers; the dispatcher's `_ => null`
/// fallback treats it as an empty descriptor (spec §6.2.6.5).
pub const TAG_OBJ: u16 = torajs_abi::Tag::Obj as u16;

/// Arr / Closure expando props-dynobj slot offset (torajs-arr
/// `ARR_PROPS_OFF` / torajs-core `CLOSURE_PROPS_OFF` mirror).
pub const CELL_PROPS_OFF: usize = torajs_abi::closure::PROPS_OFF;

/// `type_tag` mirror for Promise heap cells (torajs-promise
/// `layout.rs::TAG_PROMISE` = 8). Its lazy expando props dynobj
/// lives at +32 ([`PROMISE_PROPS_OFF`]) — +24 is the callback list.
pub const TAG_PROMISE_HDR: u16 = torajs_abi::Tag::Promise as u16;

/// Promise expando props-dynobj slot offset (torajs-promise
/// `layout.rs::Promise::props` mirror, lockstep).
pub const PROMISE_PROPS_OFF: usize = 32;

/// Map / Set heap tags (torajs-rc `Tag::Map` = 15 / `Tag::Set` = 19).
/// Set is layout-identical to Map, so both keep their lazy expando
/// props dynobj at +48 ([`MAP_PROPS_OFF`], torajs-collections
/// `layout::MAP_PROPS_OFF` mirror).
pub const TAG_MAP_HDR: u16 = torajs_abi::Tag::Map as u16;
pub const TAG_SET_HDR: u16 = torajs_abi::Tag::Set as u16;

/// Map / Set expando slot (torajs-collections mirror).
pub const MAP_PROPS_OFF: usize = 48;

/// Date heap tag (torajs-rc `Tag::Date` = 5); its lazy expando props
/// dynobj lives at +16 ([`DATE_PROPS_OFF`], torajs-date mirror).
pub const TAG_DATE_HDR: u16 = torajs_abi::Tag::Date as u16;

/// Date expando slot (torajs-date `DATE_PROPS_OFF` mirror).
pub const DATE_PROPS_OFF: usize = 16;

/// `Tag::WeakRef` / `Tag::WeakMap` / `Tag::WeakSet` header tags
/// (torajs-rc `Tag` mirror) and their expando slots — the three cells
/// grew a props slot in rotation 611 (`WeakRef` 16→24 B,
/// `WeakMap`/`WeakSet` 24→32 B); mirrors of torajs-weak's
/// `WEAKREF_PROPS_OFF` / `WEAKCOLL_PROPS_OFF`.
pub const TAG_WEAKREF_HDR: u16 = torajs_abi::Tag::WeakRef as u16;
pub const TAG_WEAKMAP_HDR: u16 = torajs_abi::Tag::WeakMap as u16;
pub const TAG_WEAKSET_HDR: u16 = torajs_abi::Tag::WeakSet as u16;
pub const WEAKREF_PROPS_OFF: usize = 16;
pub const WEAKCOLL_PROPS_OFF: usize = 24;
/// `Tag::FinalizationRegistry` and torajs-weak's `FINREG_PROPS_OFF`.
pub const TAG_FINREG_HDR: u16 = torajs_abi::Tag::FinalizationRegistry as u16;
pub const FINREG_PROPS_OFF: usize = 32;

/// RegExp heap tag (torajs-rc `Tag::RegExp` = 4); its lazy expando
/// props dynobj sits directly after the header at +8
/// ([`REGEX_PROPS_OFF`], torajs-regex `regex::REGEX_PROPS_OFF`).
pub const TAG_REGEXP_HDR: u16 = torajs_abi::Tag::RegExp as u16;

/// RegExp expando slot (torajs-regex mirror).
pub const REGEX_PROPS_OFF: usize = 8;

/// The three iterator cell tags (torajs-rc `Tag::{MapIter, ArrIter,
/// IterHelper}`). ArrIter and MapIter share a layout shape so their
/// bags sit at [`ITER_PROPS_OFF`]; the helper cell carries more state
/// and keeps its bag past it ([`ITER_HELPER_PROPS_OFF`]).
pub const TAG_MAP_ITER_HDR: u16 = torajs_abi::Tag::MapIter as u16;
pub const TAG_ARR_ITER_HDR: u16 = torajs_abi::Tag::ArrIter as u16;
pub const TAG_ITER_HELPER_HDR: u16 = torajs_abi::Tag::IterHelper as u16;

/// Iterator-cell expando slots (torajs-arr / torajs-collections /
/// torajs-anyvalue mirrors).
pub const ITER_PROPS_OFF: usize = 32;
pub const ITER_HELPER_PROPS_OFF: usize = 56;

/// ArrayBuffer heap tag (torajs-rc `Tag::ArrayBuffer` = 27). Its
/// lazy expando props dynobj lives at +32
/// ([`ARRAYBUFFER_PROPS_OFF`], torajs-buffer `arraybuffer.rs`
/// mirror).
pub const TAG_ARRAYBUFFER_HDR: u16 = torajs_abi::Tag::ArrayBuffer as u16;

/// ArrayBuffer expando slot (torajs-buffer `PROPS_OFF` mirror).
pub const ARRAYBUFFER_PROPS_OFF: usize = 32;

/// TypedArray heap tag (torajs-rc `Tag::TypedArray` = 28). Its lazy
/// expando props dynobj lives at +40 ([`TYPEDARRAY_PROPS_OFF`],
/// torajs-buffer `typedarray.rs` mirror — +32 is `kind` + pad).
pub const TAG_TYPEDARRAY_HDR: u16 = torajs_abi::Tag::TypedArray as u16;

/// TypedArray expando slot (torajs-buffer `PROPS_OFF` mirror).
pub const TYPEDARRAY_PROPS_OFF: usize = 40;

/// DataView heap tag (torajs-rc `Tag::DataView` = 29). Its lazy
/// expando props dynobj lives at +32 — deliberately the ArrayBuffer
/// offset, so every off-32 bag consumer already answers for it
/// (torajs-buffer `dataview.rs::PROPS_OFF` mirror).
pub const TAG_DATAVIEW_HDR: u16 = torajs_abi::Tag::DataView as u16;

/// `ANY_UNDEF` tag (`AnySlotTag::Undef`). Returned
/// by `get_tag` when the key is absent or `obj` is not a dynobj.
pub const ANY_UNDEF: u64 = torajs_abi::AnySlotTag::Undef as u64;

/// Synthetic `get_tag` sentinel marking an **accessor** entry — the
/// stored `value_anyv` is a cell pointing at an `AccessorPair` (RFC
/// C3). Lives one past `ANY_UNDEF` in the otherwise 0..5 AnySlotTag
/// space; never produced by the NaN-box encoder, so data-property
/// paths never see it. The SSA property-GET emit branches on it to
/// dispatch the getter.
pub const ANY_ACCESSOR: u64 = torajs_abi::ANY_ACCESSOR_TAG;

/// Mask for the low-8 ANY_TAG bits of the FFI `tag: u64` parameter
/// passed into [`crate::set::__torajs_dynobj_set`] /
/// [`crate::define::__torajs_dynobj_define`]. Callers may pass dirty
/// high bits; mask before forwarding into the NaN-box pair encoder.
pub const BUCKET_TAG_MASK: u64 = 0xff;

/// `ANY_HEAP` tag (`AnySlotTag::Heap`). Used by
/// [`crate::set::__torajs_dynobj_set`] to detect when the prior entry
/// value is a heap pointer that owes an rc-dec before overwrite.
pub const ANY_HEAP: u64 = torajs_abi::AnySlotTag::Heap as u64;

/// True when a property-key Str cell spells exactly `name`.
///
/// The arms that must hold ONE name out of an otherwise generic bag
/// walk ask this instead of each re-deriving the payload read
/// (`STR_LEN_OFF` / [`STR_DATA_OFF`]).
///
/// # Safety
/// `key` is a live Str cell.
pub(crate) unsafe fn key_is(key: *const core::ffi::c_void, name: &[u8]) -> bool {
    let len = unsafe { (key.cast::<u8>().add(STR_LEN_OFF) as *const u32).read() } as usize;
    if len != name.len() {
        return false;
    }
    let bytes = unsafe { core::slice::from_raw_parts(key.cast::<u8>().add(STR_DATA_OFF), len) };
    bytes == name
}
