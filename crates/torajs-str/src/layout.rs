//! Str block ABI constants + packed-header init + block-size
//! computation. Single source of truth for the byte layout the
//! toolchain emit layer (torajs-codegen) bakes into every Str
//! access site.
//!
//! ```text
//! Str = [header:8][length:4][_pad:4][bytes:N]   prefix 16
//!       ^             ^         ^      ^
//!       0             8        12     16    (offsets)
//! ```
//!
//! Header (8 bytes) layout matches [`torajs_rc::HeapHeader`]:
//! `refcount: u32 @0`, `type_tag: u16 @4`, `flags: u16 @6`. The
//! packed init writes all three fields in one `u64` store —
//! [`packed_header_init`] = `1 | (Tag::Str as u64) << 32 |
//! ((flags as u64) << 48)`.
//!
//! ## P11.1-S1 layout change (vs pre-S1 byte-Str)
//!
//! - `flags u16 @6` bit 1 now carries `IS_LATIN1` (1 = Latin-1
//!   payload, 0 = UTF-16 payload). `STATIC_LITERAL` keeps bit 0.
//! - `len u64 @8` is split into `length u32 @8 + _pad u32 @12`.
//!   `length` is the **code unit count** per ES spec
//!   (`String.length`): for Latin-1 = byte count; for UTF-16 = u16
//!   count. `_pad` is reserved for a future P11.x extension
//!   (hash slot / inline-cache hint / etc.).
//! - `byte_capacity` is **not stored**. Compute it from
//!   `(length, is_latin1)`: Latin-1 → `length`, UTF-16 →
//!   `length × 2`. Mirrors V8 SeqString / SpiderMonkey
//!   JSLinearString — neither stores capacity, both derive it.
//! - `STR_HDR_SIZE` = 16 and `STR_DATA_OFF` = 16 are unchanged so
//!   every emitted access against `STR_DATA_OFF` continues to
//!   resolve.
//! - S1 phase: every `alloc` path forces `is_latin1 = true`, so
//!   the payload semantics match the pre-S1 byte-Str exactly
//!   (Latin-1 0-255 ⊇ ASCII 0-127 ⊇ every existing fixture). UTF-16
//!   payload + build-time encoding decisions land in S2 / S3.

use core::num::NonZeroU32;

use torajs_rc::Tag;

use crate::max_len::{STR_MAX_LEN, str_max_bytes};

// The cell offsets and the Str-private header flags are defined in
// torajs-abi, shared with the compiler.
pub use torajs_abi::str::{
    STR_DATA_OFF, STR_FLAG_HAS_CAPACITY, STR_FLAG_IS_ASCII, STR_FLAG_IS_LATIN1, STR_HDR_SIZE,
    STR_LEN_OFF, STR_PAD_OFF,
};

/// Payload **byte** sizes the small-Str pool recycles, smallest
/// first. Consecutive powers of two, so [`pool_class_of`] is bit
/// math and every block within a class is byte-identical (no risk of
/// a small block being reused for a larger payload).
///
/// Rotation 470 — this was a single 16-byte class, and the two
/// shapes that pay for a miss are ordinary: `"  Hello42 word  " + "x"`
/// is 17 bytes and `JSON.stringify` of a four-field record is ~54,
/// so both went to `malloc`/`free` every iteration. 16..64 bytes is
/// where short JS strings live — words, keys, small records.
///
/// Note: these are **bytes**, not code units — a Latin-1 string
/// holds twice as many code units per class as a UTF-16 one.
pub const STR_POOL_PAYLOADS: [u32; 3] = [16, 32, 64];

/// Largest payload eligible for the pool — anything past it goes
/// straight to `malloc` at its exact size.
pub const STR_POOL_PAYLOAD: u32 = STR_POOL_PAYLOADS[STR_POOL_PAYLOADS.len() - 1];

/// Pool class holding a payload of `byte_capacity` bytes, or `None`
/// when it is too large to pool: the number of class payloads below
/// the largest that the capacity is past. Spelled as one compare per
/// boundary because this sits on every string allocation and release
/// (`pool_classes_are_the_powers_of_two_this_assumes` pins it against
/// the table).
#[inline]
pub const fn pool_class_of(byte_capacity: u32) -> Option<usize> {
    const _: () = assert!(STR_POOL_PAYLOADS.len() == 3);
    if byte_capacity > STR_POOL_PAYLOAD {
        return None;
    }
    Some(
        (byte_capacity > STR_POOL_PAYLOADS[0]) as usize
            + (byte_capacity > STR_POOL_PAYLOADS[1]) as usize,
    )
}

/// Number of LIFO slots in the small-Str pool. Bounded so a
/// pathological "alloc 10 000 strings then drop them all" stays
/// bounded in memory; once full, additional drops fall through to
/// `free`. 32 covers tight `(s + t).drop()` loops without bloat.
pub const STR_POOL_SLOTS: usize = 32;

/// Packed `u64` representation of a freshly-allocated Str header.
///
/// Byte layout (little-endian, all fields packed into one word):
///
/// | bits   | field    | value                       |
/// |--------|----------|-----------------------------|
/// | 0..32  | refcount | `1`                         |
/// | 32..48 | type_tag | `Tag::Str = 0`              |
/// | 48..64 | flags    | `IS_LATIN1` bit per `is_latin1` arg |
///
/// Writing this constant via `(p as *mut u64).write(...)` sets all
/// three fields in a single 8-byte store; subsequent allocator
/// stores only need to write the `length` u32 at offset
/// [`STR_LEN_OFF`] (and zero the reserved padding @
/// [`STR_PAD_OFF`] if the caller hasn't already).
///
/// Note: `Tag::Str` is repr(u16) = 0, but the cast to `u64` here
/// is safe — even if `Str` ever gets renumbered (it shouldn't, the
/// tag is wire-format), this expression still produces the
/// arithmetically correct packed word.
#[inline]
pub const fn packed_header_init(is_latin1: bool) -> u64 {
    let flags: u64 = if is_latin1 {
        STR_FLAG_IS_LATIN1 as u64
    } else {
        0
    };
    1u64 | ((Tag::Str as u64) << 32) | (flags << 48)
}

/// Block size (in bytes) that the allocator should request for a
/// Str holding `length` code units at the given `is_latin1`
/// encoding. Short strings get uniformly rounded up to
/// [`STR_POOL_PAYLOAD`] so every pooled block has the same
/// capacity (no risk of a small block being reused for a larger
/// payload). Anything past the pool cutoff pays the exact payload
/// size.
///
/// `byte_capacity = length × (if is_latin1 { 1 } else { 2 })`. Not
/// stored anywhere; recomputed here and at every drop / capacity
/// query — mirrors V8 SeqString sizing.
#[inline]
pub const fn block_size(length: u32, is_latin1: bool) -> usize {
    let byte_capacity = byte_capacity(length, is_latin1);
    let payload = match pool_class_of(byte_capacity) {
        Some(c) => STR_POOL_PAYLOADS[c],
        None => byte_capacity,
    };
    STR_HDR_SIZE + payload as usize
}

/// Byte count that a payload of `length` code units occupies at
/// the given encoding. Computed; never stored. Inline-able to a
/// `lsl` on hot paths (UTF-16) or a no-op on Latin-1.
#[inline]
pub const fn byte_capacity(length: u32, is_latin1: bool) -> u32 {
    if is_latin1 { length } else { length * 2 }
}

/// Payload capacity to take when an append has to reallocate: the
/// next power of two at or above `need`, floored at the smallest
/// pool class so a grown cell can still recycle through the pool.
///
/// Amortized doubling is what turns `acc = acc + piece` from
/// quadratic copying into linear — the same contract `Vec` and
/// `std::string` give their `push`. It costs up to 2x the payload,
/// which is why only cells that were actually appended to carry a
/// capacity at all; a plain `alloc` / `concat` result still sizes to
/// its exact length.
///
/// `None` when `need` bytes are more than a Str in that encoding holds
/// ([`str_max_bytes`]); the slack never passes that either, so an
/// append that fits it fits the longest Str.
#[inline]
pub const fn grow_capacity(need: u64, is_latin1: bool) -> Option<NonZeroU32> {
    // asked of `need - 1`, which the doubling computes anyway, so the
    // test is one mask: past 2^30 bytes, or `need == 0` wrapping
    let below = need.wrapping_sub(1);
    if below >> 30 != 0 {
        return top_capacity(need, is_latin1);
    }
    // the floor rides the doubling: the low bits set below the smallest
    // class make it the least power of two to come out
    let floored = below | (STR_POOL_PAYLOADS[0] as u64 - 1);
    // a NonZeroU32, so the caller's `None` test is one zero test where an
    // `Option<u32>` would materialize and test a tag
    NonZeroU32::new(1u32 << (u64::BITS - floored.leading_zeros()))
}

const _: () = assert!(STR_POOL_PAYLOADS[0].is_power_of_two());

/// [`grow_capacity`] for `need == 0` and past 2^30 bytes, where the
/// last doubling would pass the longest Latin-1 payload: stop there,
/// take `need` exactly when it is already past it (a UTF-16 one), or
/// answer `None` past the longest Str. Out of line, so the common grow
/// pays one compare for all of it, as it did before.
#[cold]
#[inline(never)]
const fn top_capacity(need: u64, is_latin1: bool) -> Option<NonZeroU32> {
    if need == 0 {
        return NonZeroU32::new(STR_POOL_PAYLOADS[0]);
    }
    if need > str_max_bytes(is_latin1) as u64 {
        return None;
    }
    let latin1_max = STR_MAX_LEN as u64;
    NonZeroU32::new(if need > latin1_max { need } else { latin1_max } as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_header_layout_matches_c_latin1() {
        // refcount=1 in low 32 bits, type_tag=0 (Str) at [32:48],
        // flags=IS_LATIN1 at [48:64] when is_latin1=true.
        let w = packed_header_init(true);
        assert_eq!((w & 0xFFFF_FFFF) as u32, 1, "refcount");
        assert_eq!(((w >> 32) & 0xFFFF) as u16, Tag::Str as u16, "tag");
        assert_eq!(
            ((w >> 48) & 0xFFFF) as u16,
            STR_FLAG_IS_LATIN1,
            "flags carry IS_LATIN1"
        );
    }

    #[test]
    fn packed_header_layout_matches_c_utf16() {
        // is_latin1=false → flags=0 (no IS_LATIN1 bit).
        let w = packed_header_init(false);
        assert_eq!((w & 0xFFFF_FFFF) as u32, 1, "refcount");
        assert_eq!(((w >> 32) & 0xFFFF) as u16, Tag::Str as u16, "tag");
        assert_eq!(((w >> 48) & 0xFFFF) as u16, 0, "flags clear");
    }

    /// `pool_class_of` is bit math over consecutive powers of two;
    /// this pins the table it assumes and checks every capacity in
    /// range lands in the smallest class that fits.
    #[test]
    fn pool_classes_are_the_powers_of_two_this_assumes() {
        for (i, &p) in STR_POOL_PAYLOADS.iter().enumerate() {
            assert_eq!(p, 16u32 << i, "class {i}");
        }
        for cap in 0..=(STR_POOL_PAYLOAD + 8) {
            let want = STR_POOL_PAYLOADS.iter().position(|&p| cap <= p);
            assert_eq!(pool_class_of(cap), want, "cap {cap}");
        }
    }

    #[test]
    fn block_size_short_latin1_round_up_to_pool_payload() {
        assert_eq!(block_size(0, true), STR_HDR_SIZE + 16);
        assert_eq!(block_size(1, true), STR_HDR_SIZE + 16);
        assert_eq!(block_size(15, true), STR_HDR_SIZE + 16);
        assert_eq!(block_size(16, true), STR_HDR_SIZE + 16);
    }

    #[test]
    fn block_size_long_latin1_pay_exact_payload() {
        assert_eq!(block_size(17, true), STR_HDR_SIZE + 32);
        assert_eq!(block_size(64, true), STR_HDR_SIZE + 64);
        assert_eq!(block_size(65, true), STR_HDR_SIZE + 65);
        assert_eq!(block_size(100, true), STR_HDR_SIZE + 100);
        assert_eq!(block_size(1024, true), STR_HDR_SIZE + 1024);
    }

    #[test]
    fn block_size_utf16_doubles_byte_capacity() {
        // 8 UTF-16 code units = 16 bytes = pool slot.
        assert_eq!(block_size(8, false), STR_HDR_SIZE + 16);
        // 9 code units = 18 bytes = past pool cutoff.
        assert_eq!(block_size(9, false), STR_HDR_SIZE + 32);
        assert_eq!(block_size(100, false), STR_HDR_SIZE + 200);
    }

    #[test]
    fn grow_capacity_doubles_past_the_smallest_pool_class() {
        // Anything a pool class already covers takes the class.
        let grow = |need: u64| grow_capacity(need, false).unwrap().get();
        assert_eq!(grow(0), 16);
        assert_eq!(grow(16), 16);
        // Past it: next power of two, so repeated appends reallocate
        // a logarithmic number of times.
        assert_eq!(grow(17), 32);
        assert_eq!(grow(64), 64);
        assert_eq!(grow(65), 128);
        assert_eq!(grow(800), 1024);
        // No overflow at the top: a need past the largest power of
        // two takes its exact size (the append then cannot grow
        // again, which is correct — there is no larger block).
        assert_eq!(grow(u32::MAX as u64 - 1), u32::MAX - 1);
        assert_eq!(grow(1 << 31), 1 << 31);
        // and the last doubling stops at the longest Latin-1 Str
        assert_eq!(grow((1 << 30) + 1), (1 << 31) - 1);
        assert_eq!(grow(1 << 30), 1 << 30);
        // past the longest Str in the encoding there is no capacity
        assert_eq!(grow_capacity(u32::MAX as u64, false), None);
        assert_eq!(grow_capacity(1 << 31, true), None);
        assert_eq!(
            grow_capacity((1 << 31) - 1, true).map(NonZeroU32::get),
            Some((1 << 31) - 1)
        );
    }

    #[test]
    fn grown_capacities_stay_pool_consistent() {
        // A grown cell may land back in the pool only when its
        // capacity IS a class payload, which the ladder guarantees
        // for every value the floor/doubling can produce below the
        // cutoff.
        for need in 0..=STR_POOL_PAYLOAD {
            let cap = grow_capacity(need as u64, true).unwrap().get();
            let class = pool_class_of(cap).expect("under the cutoff");
            assert_eq!(STR_POOL_PAYLOADS[class], cap, "need {need}");
        }
    }

    #[test]
    fn byte_capacity_matches_encoding() {
        assert_eq!(byte_capacity(0, true), 0);
        assert_eq!(byte_capacity(16, true), 16);
        assert_eq!(byte_capacity(0, false), 0);
        assert_eq!(byte_capacity(16, false), 32);
    }

    #[test]
    fn layout_offsets_match_c_macros() {
        assert_eq!(STR_HDR_SIZE, 16);
        assert_eq!(STR_LEN_OFF, 8);
        assert_eq!(STR_PAD_OFF, 12);
        assert_eq!(STR_DATA_OFF, 16);
        assert_eq!(STR_POOL_PAYLOAD, 64);
        assert_eq!(STR_POOL_PAYLOADS, [16, 32, 64]);
        assert_eq!(STR_POOL_SLOTS, 32);
        assert_eq!(STR_FLAG_IS_LATIN1, 0x0002);
        assert_eq!(STR_FLAG_HAS_CAPACITY, 0x0800);
    }
}
