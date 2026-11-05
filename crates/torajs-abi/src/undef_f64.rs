//! The `f64` spelling of `undefined` in an unboxed `number` slot.

/// Bits of the `f64` an unboxed `number` slot holds when the value it
/// stands for is `undefined`: a read past the end of a `number[]`, a
/// `Map<K, number>` miss, an uninitialized `number` field, a
/// generator's completion value.
///
/// It is a signaling NaN (quiet bit 51 clear) with a non-zero payload
/// whose low byte echoes [`VALUE_UNDEFINED`](crate::nanbox::VALUE_UNDEFINED).
/// Floating-point arithmetic on every supported target sets the quiet
/// bit of a signaling NaN operand, so no arithmetic result carries
/// these bits and a bitwise compare tells `undefined` from `NaN`.
/// Whatever moves such a slot into a NaN-boxed value maps these bits
/// to `VALUE_UNDEFINED`.
pub const F64_UNDEF_SENTINEL_BITS: u64 = 0x7FF4_0000_0000_000A;

const _: () = {
    assert!(F64_UNDEF_SENTINEL_BITS & 0x7FF0_0000_0000_0000 == 0x7FF0_0000_0000_0000);
    assert!(F64_UNDEF_SENTINEL_BITS & (1 << 51) == 0);
    assert!(F64_UNDEF_SENTINEL_BITS & ((1 << 51) - 1) != 0);
    assert!(F64_UNDEF_SENTINEL_BITS & 0xFF == crate::nanbox::VALUE_UNDEFINED);
};
