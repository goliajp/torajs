//! The NaN-boxed 64-bit value: every JS value in one word, JSC's
//! double-encode-offset layout.
//!
//! ```text
//! 0x0007_0000_0000_0000 <= encoded f64 < 0xFFFE_0000_0000_0000
//! 0xFFFE_0000_0000_0000 <= encoded i32  (top 16 bits == TAG_TYPE_NUMBER)
//! 0x0001_xxxx_xxxx_xxxx    short string (top 16 bits == SHORT_STR_TAG)
//! 0x0000_0000_0000_0000    reserved (empty slot)
//! 0x0000_0000_0000_0002    VALUE_NULL
//! 0x0000_0000_0000_000A    VALUE_UNDEFINED
//! 0x0000_0000_0000_0006    VALUE_FALSE
//! 0x0000_0000_0000_0007    VALUE_TRUE
//! 0x0000_xxxx_xxxx_xxx0    pointer to a heap object (8-aligned, 48-bit VA)
//! ```

/// One NaN-boxed value. Passed as `i64` / `u64` across `extern "C"`.
pub type AnyValue = u64;

/// Top-16-bit tag of an encoded `i32`; the low 32 bits carry it.
pub const TAG_TYPE_NUMBER: u64 = 0xFFFE_0000_0000_0000;

/// Added to the bits of an `f64` so that every double lands in
/// `[DOUBLE_ENCODE_OFFSET, TAG_TYPE_NUMBER)`, above the sentinels and
/// below the `i32` tag.
pub const DOUBLE_ENCODE_OFFSET: u64 = 0x0007_0000_0000_0000;

/// Bit 1: set on the null / undefined / boolean sentinels, clear on
/// every heap pointer (8-aligned).
pub const TAG_BIT_TYPE_OTHER: u64 = 0x0000_0000_0000_0002;

/// Bit 2: set on the boolean sentinels only.
pub const TAG_BIT_BOOL: u64 = 0x0000_0000_0000_0004;

/// Bit 3: set on `undefined` only.
pub const TAG_BIT_UNDEFINED: u64 = 0x0000_0000_0000_0008;

/// `false` = 0x06.
pub const VALUE_FALSE: AnyValue = TAG_BIT_TYPE_OTHER | TAG_BIT_BOOL;

/// `true` = 0x07.
pub const VALUE_TRUE: AnyValue = TAG_BIT_TYPE_OTHER | TAG_BIT_BOOL | 1;

/// `null` = 0x02.
pub const VALUE_NULL: AnyValue = TAG_BIT_TYPE_OTHER;

/// `undefined` = 0x0A.
pub const VALUE_UNDEFINED: AnyValue = TAG_BIT_TYPE_OTHER | TAG_BIT_UNDEFINED;

/// Mask of the top 16 bits, which select the encoding region.
pub const TOP_16_MASK: u64 = 0xFFFF_0000_0000_0000;

/// Top 16 bits of a short string: bits 47..40 hold the length
/// (0..=[`SHORT_STR_CAP`]) and bits 39..0 the bytes, first byte lowest.
pub const SHORT_STR_TAG: u64 = 0x0001_0000_0000_0000;

/// Most bytes a short string carries inline.
pub const SHORT_STR_CAP: usize = 5;

/// `true` iff `v` encodes an `i32`.
#[inline]
pub const fn is_int32(v: AnyValue) -> bool {
    (v & TOP_16_MASK) == TAG_TYPE_NUMBER
}

/// `true` iff `v` encodes an `f64` (any finite, ±0, NaN, ±Inf).
#[inline]
pub const fn is_double(v: AnyValue) -> bool {
    (v & TAG_TYPE_NUMBER) != 0 && !is_int32(v)
}

/// `true` iff `v` encodes a heap pointer: top 16 bits clear (which
/// also excludes short strings), [`TAG_BIT_TYPE_OTHER`] clear (which
/// excludes the sentinels), and not the reserved 0.
#[inline]
pub const fn is_cell(v: AnyValue) -> bool {
    (v & TOP_16_MASK) == 0 && (v & TAG_BIT_TYPE_OTHER) == 0 && v != 0
}

/// `true` iff `v` encodes a short string.
#[inline]
pub const fn is_short_str(v: AnyValue) -> bool {
    (v & TOP_16_MASK) == SHORT_STR_TAG
}

/// Byte length of a short string (bits 47..40). The caller has checked
/// [`is_short_str`].
#[inline]
pub const fn short_str_len(v: AnyValue) -> u8 {
    ((v >> 40) & 0xFF) as u8
}

/// The five payload bytes of a short string, first byte first; bytes
/// past its length read 0. The caller has checked [`is_short_str`].
#[inline]
pub const fn short_str_bytes(v: AnyValue) -> [u8; SHORT_STR_CAP] {
    let payload = v & 0x0000_00FF_FFFF_FFFF;
    [
        (payload) as u8,
        (payload >> 8) as u8,
        (payload >> 16) as u8,
        (payload >> 24) as u8,
        (payload >> 32) as u8,
    ]
}

/// Encode `bytes` as a short string, or `None` when it is longer than
/// [`SHORT_STR_CAP`]. The empty string is a short string.
#[inline]
pub fn try_box_short_str(bytes: &[u8]) -> Option<AnyValue> {
    if bytes.len() > SHORT_STR_CAP {
        return None;
    }
    let mut payload: u64 = 0;
    for (i, &b) in bytes.iter().enumerate() {
        payload |= (b as u64) << (i * 8);
    }
    Some(SHORT_STR_TAG | ((bytes.len() as u64) << 40) | payload)
}

/// `true` iff `v` is `null`.
#[inline]
pub const fn is_null(v: AnyValue) -> bool {
    v == VALUE_NULL
}

/// `true` iff `v` is `undefined`.
#[inline]
pub const fn is_undefined(v: AnyValue) -> bool {
    v == VALUE_UNDEFINED
}

/// `true` iff `v` is `false` or `true`.
#[inline]
pub const fn is_bool(v: AnyValue) -> bool {
    (v & !1u64) == VALUE_FALSE
}

/// `true` iff `v` is `true`.
#[inline]
pub const fn is_true(v: AnyValue) -> bool {
    v == VALUE_TRUE
}

/// `true` iff `v` is `false`.
#[inline]
pub const fn is_false(v: AnyValue) -> bool {
    v == VALUE_FALSE
}

/// `true` for every value that is not a heap pointer, short strings
/// included.
#[inline]
pub const fn is_primitive(v: AnyValue) -> bool {
    !is_cell(v)
}

/// The `i32` in `v`: its low 32 bits. The caller has checked
/// [`is_int32`].
#[inline]
pub const fn as_int32(v: AnyValue) -> i32 {
    v as i32
}

/// The `f64` in `v`. The caller has checked [`is_double`].
#[inline]
pub const fn as_double(v: AnyValue) -> f64 {
    f64::from_bits(v.wrapping_sub(DOUBLE_ENCODE_OFFSET))
}

/// The boolean in `v`: its low bit. The caller has checked [`is_bool`].
#[inline]
pub const fn as_bool(v: AnyValue) -> bool {
    (v & 1) != 0
}

/// Encode an `i32`.
#[inline]
pub const fn box_int32(x: i32) -> AnyValue {
    TAG_TYPE_NUMBER | (x as u32 as u64)
}

/// Encode an `f64`.
///
/// Some negative NaN payloads (raw top 16 bits `0xFFF7` and
/// `0xFFF9..=0xFFFF`) wrap past the double range once offset and would
/// read back as an `i32`, a pointer, a short string or a sentinel. Any
/// encoding that [`is_double`] rejects is one of those and becomes the
/// canonical NaN instead, as V8, JSC and SpiderMonkey canonicalize.
#[inline]
pub const fn box_double(x: f64) -> AnyValue {
    let encoded = f64::to_bits(x).wrapping_add(DOUBLE_ENCODE_OFFSET);
    if !is_double(encoded) {
        return f64::to_bits(f64::NAN).wrapping_add(DOUBLE_ENCODE_OFFSET);
    }
    encoded
}

/// Encode an `i64`: as an `i32` when it fits, otherwise as the nearest
/// `f64` (JS numbers are doubles).
#[inline]
pub const fn box_i64(x: i64) -> AnyValue {
    if x >= i32::MIN as i64 && x <= i32::MAX as i64 {
        box_int32(x as i32)
    } else {
        box_double(x as f64)
    }
}

/// Encode a boolean.
#[inline]
pub const fn box_bool(b: bool) -> AnyValue {
    if b { VALUE_TRUE } else { VALUE_FALSE }
}
