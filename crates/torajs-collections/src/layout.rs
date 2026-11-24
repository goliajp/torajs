//! Map / Set heap-block layout constants + struct shapes.
//!
//! Layout carried over 1:1 from the pre-rewrite `runtime_map.c`
//! (same separately-compiled contract pattern torajs-arr /
//! torajs-dynobj use for shared headers). `#[repr(C)]` on the
//! structs guaranteed ABI-compat with the C side during the
//! progressive P4.3 port (C side deleted at the P4.3-i closer).
//!
//! ```text
//! Map struct (64 bytes, 8-byte aligned):
//!   offset 0  : universal heap header (8B; refcount + type_tag + flags)
//!   offset 8  : n_entries    (u32) — live entry count (`size()` returns this)
//!   offset 12 : n_used       (u32) — entries[] occupied prefix incl. tombstones
//!   offset 16 : entries_cap  (u32)
//!   offset 20 : slots_count  (u32)
//!   offset 24 : n_tombstones (u32) — slot-side tombstone count
//!   offset 28 : generation   (u32) — bumped when entries move or are wiped
//!   offset 32 : slots        (*MapSlot)
//!   offset 40 : entries      (*MapEntry)
//!   offset 48 : props        (*DynObj) — lazy own-property bag
//!   offset 56 : cursors      (*MapCursor) — walks in progress (`crate::cursor`)
//!
//! MapSlot — 8 bytes:
//!   (hash:u32 hi32) | (entry_idx:u32 lo32)
//!     hash: 0 reserved as ENTRY_HASH_TOMBSTONE on the entry side;
//!           slot side uses SLOT_EMPTY / SLOT_TOMBSTONE sentinels on
//!           the low 32 bits.
//!     entry_idx: SLOT_EMPTY (0xFFFFFFFF) / SLOT_TOMBSTONE (0xFFFFFFFE)
//!                or a valid index into entries[].
//!
//! MapEntry (24 bytes, Step 7e-C shrink from 40):
//!   offset 0  : hash       (u32) — 0 = entry-side tombstone, else live
//!   offset 4  : _pad       (u32)
//!   offset 8  : key_anyv   (u64) — NaN-box AnyValue (key_tag + key_payload)
//!   offset 16 : value_anyv (u64) — NaN-box AnyValue (value_tag + value_payload)
//!
//! Decode via `__torajs_anyv_unbox_tag` / `_unbox_value` from
//! torajs-anyvalue; encode via `_box_from_pair`. Halves entries[] cache
//! footprint (3 entries/cache-line instead of ≤2; 40% memory saved per
//! entry).
//! ```

use core::ffi::c_void;

/// `type_tag` value for Map heap blocks (matches `torajs_rc::Tag::Map`
/// = 15; pre-rewrite `__TORAJS_TAG_MAP`).
pub const TAG_MAP: u16 = torajs_abi::Tag::Map as u16;

/// `type_tag` value for Set heap blocks (matches `torajs_rc::Tag::Set`
/// = 19). Set heap layout is identical to Map (same `Map` struct), but
/// gets its own type_tag so the AnyValue tag-walker can route to the
/// `Set(N) {…}` printer instead of mis-printing as Map.
pub const TAG_SET: u16 = torajs_abi::Tag::Set as u16;

/// ANY-slot tag values (mirror of `torajs_rc::AnySlotTag`).
pub const ANY_NULL: u8 = torajs_abi::AnySlotTag::Null as u8;
pub const ANY_BOOL: u8 = torajs_abi::AnySlotTag::Bool as u8;
pub const ANY_I64: u8 = torajs_abi::AnySlotTag::I64 as u8;
pub const ANY_F64: u8 = torajs_abi::AnySlotTag::F64 as u8;
pub const ANY_HEAP: u8 = torajs_abi::AnySlotTag::Heap as u8;
pub const ANY_UNDEF: u8 = torajs_abi::AnySlotTag::Undef as u8;

/// `STR` heap type_tag — used by [`crate::hash`] and [`crate::eq`] to
/// detect string keys for byte-content hashing / comparison vs the
/// pointer-identity fallback for other heap types.
pub const TAG_STR: u16 = torajs_abi::Tag::Str as u16;

/// `BigInt` heap type_tag (mirror of `torajs-bigint::layout::TAG_BIGINT`,
/// narrow-ABI constant replication same as [`TAG_STR`]). BigInt keys
/// compare by value under SameValueZero (§7.2.10), so [`crate::hash`] /
/// [`crate::eq`] need the sign-and-magnitude layout below.
pub const TAG_BIGINT: u16 = torajs_abi::Tag::BigInt as u16;

/// Offset of the BigInt `sign` u32 (0 = non-negative, 1 = negative).
pub const BIGINT_SIGN_OFF: usize = 8;

/// Offset of the BigInt `len` u32 (number of u64 limbs; 0 = zero).
pub const BIGINT_LEN_OFF: usize = 12;

/// Offset of `words[0]` — little-endian u64 limb array, canonical
/// (no leading zero limbs; `len == 0` implies `sign == 0`).
pub const BIGINT_WORDS_OFF: usize = 16;

/// Header flag of a Map created for a `Map<K, number>` binding: its
/// values stay numbers or undefined (`crate::value_lane`). Mirror of
/// `torajs_rc::FLAG_MAP_VALUES_NUMBER` (bit 10, Map-private).
pub const FLAG_MAP_VALUES_NUMBER: u16 = torajs_abi::FLAG_MAP_VALUES_NUMBER;

/// Initial `entries[]` capacity at create.
pub const MAP_ENTRIES_INITIAL: u32 = 8;

/// Initial `slots[]` count at create. MUST be a power of 2.
pub const MAP_SLOTS_INITIAL: u32 = 16;

/// Load-factor numerator: rehash when `n_used * 4 > slots_count * 3`.
pub const MAP_LOAD_NUMER: u32 = 3;
pub const MAP_LOAD_DENOM: u32 = 4;

/// Entry-side tombstone marker. A `MapEntry::hash == 0` means the
/// entry was deleted; iter walks must skip. Live entries always have
/// `hash >= 1` (the hash routine `| 1`s the low bit before return).
pub const ENTRY_HASH_TOMBSTONE: u32 = 0;

/// Slot-side empty sentinel — stored in low 32 bits of `MapSlot`.
pub const SLOT_EMPTY: u32 = 0xFFFF_FFFF;

/// Slot-side tombstone sentinel — stored in low 32 bits of `MapSlot`.
/// Lookup and insert walk past it; an insert never fills it, and the
/// next rehash drops it.
pub const SLOT_TOMBSTONE: u32 = 0xFFFF_FFFE;

/// 64-bit slot: `(hash << 32) | entry_idx`.
pub type MapSlot = u64;

/// Pack (hash, entry_idx) into a slot.
#[inline]
pub const fn slot_make(hash: u32, idx: u32) -> MapSlot {
    ((hash as u64) << 32) | (idx as u64)
}

/// Unpack hash from a slot.
#[inline]
pub const fn slot_hash(s: MapSlot) -> u32 {
    (s >> 32) as u32
}

/// Unpack entry index from a slot.
#[inline]
pub const fn slot_index(s: MapSlot) -> u32 {
    (s & 0xFFFF_FFFF) as u32
}

/// The universal heap header at offset 0 of every refcounted cell.
pub use torajs_abi::HeapHeader;

/// `MapEntry` — 24 bytes (Step 7e-C: was 40 bytes pre-NaN-box).
/// `hash` is the cached entry-side hash (`0` = entry-side tombstone,
/// else live; the hash routine `| 1`s the low bit to guarantee >= 1).
/// `key_anyv` / `value_anyv` carry the slot's `(tag, payload)` pair as
/// a single NaN-box AnyValue immediate (encode via
/// `__torajs_anyv_box_from_pair`, decode via `_unbox_tag` / `_unbox_value`).
/// The `_pad` field is an ABI alignment filler (only referenced by the
/// struct layout, never by name).
#[allow(dead_code)]
#[repr(C)]
pub struct MapEntry {
    pub hash: u32,
    pub _pad: u32,
    pub key_anyv: u64,
    pub value_anyv: u64,
}

/// `Map` struct — fits the C-side `Map` shape 1:1.
#[repr(C)]
pub struct Map {
    pub header: HeapHeader,
    pub n_entries: u32,
    pub n_used: u32,
    pub entries_cap: u32,
    pub slots_count: u32,
    pub n_tombstones: u32,
    /// Bumped by every write that moves entries to new indices or
    /// wipes them (rehash, clear); insert and delete leave existing
    /// indices where they are. An entry index taken while it held a
    /// value is still that key's entry as long as this has not moved
    /// and the entry is not a tombstone.
    pub generation: u32,
    pub slots: *mut MapSlot,
    pub entries: *mut MapEntry,
    /// Lazy own-property bag — a Map / Set instance is an ordinary
    /// object (§24.1.6 / §24.2.6) whose entry table is INTERNAL
    /// state, so `m.zz = 1` is an ordinary own property and must
    /// land somewhere. NULL until the first non-index write; the
    /// same lazily-allocated DynObj shape Promise / wrapper /
    /// buffer cells carry (see [`MAP_PROPS_OFF`]).
    pub props: *mut c_void,
    /// Head of the chain of walks in progress over this Map
    /// ([`crate::cursor`]); compaction and `clear` rewrite their
    /// positions. NULL when nothing walks it.
    pub cursors: *mut crate::cursor::MapCursor,
}

/// Byte offset of [`Map::props`] — mirrored by torajs-anyvalue
/// (`member_get_layout::MAP_PROPS_OFF`) and torajs-meta
/// (`obj_own_keys_layout`), the same narrow-ABI constant
/// replication [`STR_LEN_OFF`] uses.
pub const MAP_PROPS_OFF: usize = 48;

/// `STR_LEN_OFF` mirror (Str layout — for hash_bytes / eq in later
/// sub-steps). Hardcoded duplicate of torajs-str — same dep-avoidance
/// pattern torajs-dynobj uses.
pub const STR_LEN_OFF: usize = torajs_abi::str::STR_LEN_OFF;
pub const STR_DATA_OFF: usize = torajs_abi::str::STR_DATA_OFF;

/// Cast a `*mut c_void` heap pointer to a `*mut Map`.
///
/// # Safety
/// Only reinterprets the pointer; callers dereferencing the result need `p` to be a live Map cell.
#[inline]
pub unsafe fn as_map(p: *mut c_void) -> *mut Map {
    p as *mut Map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_layouts_match_c() {
        assert_eq!(core::mem::size_of::<HeapHeader>(), 8);
        // MapEntry: hash(4) + _pad(4) + key_anyv(8) + value_anyv(8) = 24.
        assert_eq!(core::mem::size_of::<MapEntry>(), 24);
        // Map: hdr(8) + 6×u32(24) + 2×ptr(16) + props(8) + cursors(8) = 64.
        assert_eq!(core::mem::size_of::<Map>(), 64);
        assert_eq!(core::mem::align_of::<Map>(), 8);

        assert_eq!(core::mem::offset_of!(MapEntry, hash), 0);
        assert_eq!(core::mem::offset_of!(MapEntry, key_anyv), 8);
        assert_eq!(core::mem::offset_of!(MapEntry, value_anyv), 16);

        assert_eq!(core::mem::offset_of!(Map, header), 0);
        assert_eq!(core::mem::offset_of!(Map, n_entries), 8);
        assert_eq!(core::mem::offset_of!(Map, n_used), 12);
        assert_eq!(core::mem::offset_of!(Map, entries_cap), 16);
        assert_eq!(core::mem::offset_of!(Map, slots_count), 20);
        assert_eq!(core::mem::offset_of!(Map, n_tombstones), 24);
        assert_eq!(core::mem::offset_of!(Map, slots), 32);
        assert_eq!(core::mem::offset_of!(Map, entries), 40);
        assert_eq!(core::mem::offset_of!(Map, props), MAP_PROPS_OFF);
        assert_eq!(MAP_PROPS_OFF, 48);
        assert_eq!(core::mem::offset_of!(Map, cursors), 56);
    }

    #[test]
    fn slot_pack_unpack_roundtrip() {
        let s = slot_make(0xdeadbeef, 0x12345678);
        assert_eq!(slot_hash(s), 0xdeadbeef);
        assert_eq!(slot_index(s), 0x12345678);
    }

    #[test]
    fn sentinels_disjoint() {
        assert_ne!(SLOT_EMPTY, SLOT_TOMBSTONE);
        assert_ne!(SLOT_EMPTY, 0);
        assert_ne!(SLOT_TOMBSTONE, 0);
    }
}
