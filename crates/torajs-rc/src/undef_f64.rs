//! The F64 spelling of `undefined` — the runtime's one copy of the
//! sentinel the compiler mints (`ssa_lower_undef_f64_source`).

/// The NaN payload a `number[]` read past the end answers, and a
/// generator step's completion value (RFC 20260805). Mirror of the
/// compiler's `F64_UNDEF_SENTINEL_BITS`; the two must agree. A typed
/// `number` slot crossing into the any world by REFLECTION (a struct
/// field read through an `any` receiver) normalizes it to `undefined`
/// here, the way the compiled crossing (`box_f64_or_undef`) does.
///
/// A signaling NaN (quiet bit 51 clear): FP arithmetic on every target
/// sets the quiet bit of such an operand, so no arithmetic result
/// wears these bits.
pub const F64_UNDEF_SENTINEL_BITS: u64 = 0x7FF4_0000_0000_000A;

const _: () = {
    assert!(F64_UNDEF_SENTINEL_BITS & 0x7FF0_0000_0000_0000 == 0x7FF0_0000_0000_0000);
    assert!(F64_UNDEF_SENTINEL_BITS & (1 << 51) == 0);
    assert!(F64_UNDEF_SENTINEL_BITS & ((1 << 51) - 1) != 0);
};

#[cfg(test)]
mod tests {
    use super::F64_UNDEF_SENTINEL_BITS as S;
    use std::hint::black_box;

    fn s() -> f64 {
        black_box(f64::from_bits(S))
    }

    #[test]
    fn arithmetic_never_hands_the_sentinel_back() {
        let one = black_box(1.0f64);
        let results = [
            ("s + 1", s() + one),
            ("-0 - s", black_box(-0.0f64) - s()),
            ("s * 1", s() * one),
            ("s / 2", s() / black_box(2.0f64)),
            ("sqrt s", s().sqrt()),
            ("s + s", s() + s()),
            ("NaN + s", black_box(f64::NAN) + s()),
            ("s + NaN", s() + black_box(f64::NAN)),
        ];
        for (what, r) in results {
            assert!(r.is_nan(), "{what}");
            assert_ne!(r.to_bits() & !(1 << 63), S, "{what}: {:#x}", r.to_bits());
        }
    }

    // sign-bit writes are not arithmetic and carry the payload through
    #[test]
    fn sign_bit_writes_keep_the_payload() {
        assert_eq!(s().abs().to_bits(), S);
        assert_eq!((-s()).to_bits(), S | (1 << 63));
        assert_eq!((-s()).abs().to_bits(), S);
    }
}
