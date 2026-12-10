//! Runtime constants the SSA spells inline.

/// The name prefix of a function's owned copy and its adapter
/// (`ssa_lower_tail_call::own`). The adapter's call of the copy is its tail
/// call, so the copy never inlines into it: the splice would turn the
/// copy's own tail call into a branch to the adapter's return.
pub const TAIL_COPY_PREFIX: &str = "__ptco_";
/// The any-slot tag of a heap cell as `__torajs_anyv_box_from_pair`
/// reads it (torajs-rc `AnySlotTag::Heap`); every other tag boxes an
/// immediate, which no rc kernel touches.
pub const ANY_SLOT_TAG_HEAP: i64 = torajs_abi::AnySlotTag::Heap as i64;
/// Heap-header flag bits (the u16 at +6) that change without a call
/// naming the object: the cycle collector's buffered and color bits.
/// Every other flag moves only inside a runtime call handed the object.
pub const HEADER_FLAGS_COLLECTOR: u16 = torajs_abi::FLAG_BUFFERED | torajs_abi::COLOR_MASK;
/// The header word of a dense `any[]`: `FLAG_ARR_ANY` in the flag
/// half, as the inline element read tests it (`and word, mask` then
/// `icmp eq` against this).
pub const HEADER_WORD_ARR_ANY: i64 = (torajs_abi::FLAG_ARR_ANY as i64) << 48;
/// `FLAG_ARR_ANY_HOLEY` in the header word: an `any[]` cell whose slots
/// may hold the hole word `0`. The inline element read masks it, and the
/// passes that rewrite that read's tests name it through this.
pub const HEADER_WORD_ARR_ANY_HOLEY: i64 = (torajs_abi::FLAG_ARR_ANY_HOLEY as i64) << 48;

/// The quiet NaN an AArch64 FP instruction returns under FPCR.DN,
/// which the program entry selects: every NaN arithmetic produces at
/// run time has exactly these bits, whatever payload its operands
/// carried.
pub const DEFAULT_NAN_BITS: u64 = 0x7FF8_0000_0000_0000;

/// An f64 computed at compile time, as the machine would have
/// produced it. Host f64 arithmetic propagates an operand's NaN
/// payload, and a payload is not inert here: the F64 `undefined`
/// sentinel is a NaN with one, so folding `undefined + 1` on the host
/// would hand back `undefined` where the instruction gives a plain
/// NaN. Every constant fold of an f64 result goes through this.
pub fn fold_f64_result(x: f64) -> f64 {
    if x.is_nan() {
        f64::from_bits(DEFAULT_NAN_BITS)
    } else {
        x
    }
}
