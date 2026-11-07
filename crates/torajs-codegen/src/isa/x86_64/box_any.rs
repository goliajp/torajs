//! `InstKind::BoxAny(tag, v)`: the NaN-box encode of a value whose
//! `AnySlotTag` is known at compile time, in place of a call to
//! `__torajs_anyv_box_from_pair`, whose table `encode_const` follows
//! for a constant operand.
//!
//! The arms (`v` the operand, `d` the result, rcx / rdx / xmm13
//! scratch; every sequence reads `v` before it writes `d`, so the two
//! may share a register):
//!
//! ```text
//! int (i64)   movsxd rcx, v32 ; cmp rcx, v ; jne wide
//!             mov d32, v32 ; movabs rcx, TAG ; or d, rcx ; jmp done
//!       wide: cvtsi2sd xmm13, v ; movq d, xmm13 ; movabs rcx, OFFSET ; add d, rcx
//! int (i32)   mov d32, v32 ; movabs rcx, TAG ; or d, rcx
//! double      movabs rcx, OFFSET ; add rcx, v ; mov rdx, rcx ; shr rdx, 48
//!             cmp edx, 1 ; jbe nan ; cmp edx, TAG >> 48 ; je nan
//!             mov d, rcx ; jmp done
//!        nan: movabs d, NAN
//! heap        mov d, v ; test d, d ; mov ecx, NULL ; cmove d, rcx
//! bool        xor ecx, ecx ; test v, v ; setne cl ; lea d, [rcx + FALSE]
//! null/undef  mov d32, NULL / UNDEFINED
//! ```
//!
//! An integer converted to a double is never a NaN, so the int arm's
//! wide path needs no collision check; the double arm's predicate is
//! `is_double` bit for bit (top 15 bits not all clear, top 16 bits not
//! the number tag) and a miss is the canonical NaN.

use torajs_abi::nanbox::{
    DOUBLE_ENCODE_OFFSET, TAG_TYPE_NUMBER, VALUE_FALSE, VALUE_NULL, VALUE_TRUE, box_double,
};
use torajs_core::ssa::{Function, Operand, Type, ValueId};
use torajs_x86::{
    Cond, Gpr as X, Mem, add_rr, cmovcc_rr, cmp_rr, cmp32_ri, cvtsi2sd_xr, jmp_rel8, lea_rm,
    mov_rr, mov32_ri, mov32_rr, movabs, movq_rx, movsxd_rr, or_rr, setcc8_r, shr_ri, test_rr,
    xor32_rr,
};

use super::frame::put;
use super::operand::{
    FpScratch, LHS, RHS, TMP, def_gpr, gpr_in, load_const, mov_if, seq, store_gpr, unless,
};
use crate::isa::Isa;
use crate::isa::box_const::{TAG_BOOL, TAG_DOUBLE, TAG_HEAP, TAG_INT, const_payload, encode_const};
use crate::regalloc::Assignment;

// box_bool sets the low bit of false, which the bool arm adds
const _: () = assert!(VALUE_FALSE & 1 == 0 && VALUE_TRUE == VALUE_FALSE + 1);
const NUMBER_TOP: i32 = (TAG_TYPE_NUMBER >> 48) as i32;

/// `r = box_any tag, op`.
pub(super) fn emit<C: Isa>(
    code: &mut Vec<u8>,
    func: &Function,
    r: ValueId,
    (tag, op): (i64, &Operand),
    alloc: &Assignment,
) {
    let (d, spill) = def_gpr(alloc, r);
    if let Some(bits) = const_payload(op) {
        load_const(code, d, encode_const(tag, bits) as i64);
        store_gpr(code, d, spill);
        return;
    }
    let v = |code: &mut Vec<u8>| gpr_in(code, op, LHS, alloc);
    match tag {
        TAG_INT => {
            let narrow = matches!(op, Operand::Value(x) if func.value_type(*x) == Type::I32);
            let v = v(code);
            int::<C>(code, d, v, narrow);
        }
        TAG_DOUBLE => {
            let v = v(code);
            double(code, d, v);
        }
        TAG_HEAP => {
            let v = v(code);
            mov_if(code, d, v);
            put(code, test_rr(d, d));
            put(code, mov32_ri(RHS, VALUE_NULL as u32));
            put(code, cmovcc_rr(Cond::E, d, RHS));
        }
        TAG_BOOL => {
            let v = v(code);
            put(code, xor32_rr(RHS, RHS));
            put(code, test_rr(v, v));
            put(code, setcc8_r(Cond::Ne, RHS));
            put(code, lea_rm(d, Mem::base_disp(RHS, VALUE_FALSE as i32)));
        }
        // null, undefined and every other tag ignore the payload
        _ => load_const(code, d, encode_const(tag, 0) as i64),
    }
    store_gpr(code, d, spill);
}

/// An integer `v` into `d`: an int32 under the number tag, any other
/// i64 as the double it converts to.
fn int<C: Isa>(code: &mut Vec<u8>, d: X, v: X, narrow: bool) {
    let mut fast = seq(&[mov32_rr(d, v), movabs(RHS, TAG_TYPE_NUMBER), or_rr(d, RHS)]);
    if narrow {
        code.extend(fast);
        return;
    }
    let wide = seq(&[
        cvtsi2sd_xr(C::FLHS, v),
        movq_rx(d, C::FLHS),
        movabs(RHS, DOUBLE_ENCODE_OFFSET),
        add_rr(d, RHS),
    ]);
    put(&mut fast, jmp_rel8(wide.len() as i8));
    put(code, movsxd_rr(RHS, v));
    put(code, cmp_rr(RHS, v));
    unless(code, Cond::Ne, &fast);
    code.extend(wide);
}

/// The bits of a double `v` into `d`, offset; a NaN that would collide
/// with another encoding becomes the canonical one.
fn double(code: &mut Vec<u8>, d: X, v: X) {
    put(code, movabs(RHS, DOUBLE_ENCODE_OFFSET));
    put(code, add_rr(RHS, v));
    put(code, mov_rr(TMP, RHS));
    put(code, shr_ri(TMP, 48));
    let mut nan = Vec::new();
    load_const(&mut nan, d, box_double(f64::NAN) as i64);
    let mut ok = seq(&[mov_rr(d, RHS)]);
    put(&mut ok, jmp_rel8(nan.len() as i8));
    let mut not_number = seq(&[cmp32_ri(TMP, NUMBER_TOP)]);
    unless(&mut not_number, Cond::E, &ok);
    put(code, cmp32_ri(TMP, 1));
    unless(code, Cond::Be, &not_number);
    code.extend(nan);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_double_arm_tests_what_is_double_tests() {
        // after the offset, a top half-word of 0 or 1 or the number tag
        // is not a double
        for bits in [0u64, 1 << 48, f64::NAN.to_bits(), u64::MAX, 0xFFF9 << 48] {
            let boxed = bits.wrapping_add(DOUBLE_ENCODE_OFFSET);
            let top = (boxed >> 48) as i32;
            let emitted = !(top <= 1 || top == NUMBER_TOP);
            assert_eq!(emitted, torajs_abi::nanbox::is_double(boxed), "{bits:#x}");
        }
        assert_eq!(box_double(f64::NAN), 0x7FFF << 48);
    }
}
