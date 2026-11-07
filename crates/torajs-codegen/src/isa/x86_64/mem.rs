//! Loads, stores and stack-slot addresses. Widths follow AArch64's
//! lowering: an f64 moves eight bytes through an xmm register, an I32
//! four (a load zero-extends), anything else eight.

use torajs_core::ssa::{Operand, Type, ValueId};
use torajs_x86::{
    Gpr as X, Mem, Scale, lea_rm, mov_mi32, mov_mr, mov_rm, mov32_mi, mov32_mr, mov32_rm, movsd_mx,
    movsd_xm, movzx8_rm, movzx16_rm,
};

use super::frame::put;
use super::operand::{
    FpScratch, LHS, RHS, TMP, addr, const_word, def_gpr, def_xmm, gpr_in, imm32, index, load_const,
    slot, store_gpr, store_xmm, xmm_in,
};
use super::regs::gpr;
use crate::isa::Isa;
use crate::reg::Reg;
use crate::regalloc::Assignment;

/// An alloca result in a register takes its slot's address; a spilled
/// one emits nothing, as every read recomputes it.
pub(super) fn alloca(code: &mut Vec<u8>, r: ValueId, alloc: &Assignment) {
    if let Reg::Gpr(dst) = alloc.of(r) {
        put(code, lea_rm(gpr(dst), slot(alloc.alloca_offset_of(r))));
    }
}

/// `r = *(ty *)m`.
fn load_at<C: Isa>(code: &mut Vec<u8>, ty: Type, r: ValueId, m: Mem, alloc: &Assignment) {
    if ty == Type::F64 {
        let (dst, spill) = def_xmm::<C>(alloc, r);
        put(code, movsd_xm(dst, m));
        store_xmm(code, dst, spill);
        return;
    }
    let (dst, spill) = def_gpr(alloc, r);
    put(
        code,
        if ty == Type::I32 {
            mov32_rm(dst, m)
        } else {
            mov_rm(dst, m)
        },
    );
    store_gpr(code, dst, spill);
}

/// `r = load ty, ptr + offset`.
pub(super) fn load<C: Isa>(
    code: &mut Vec<u8>,
    (ty, r): (Type, ValueId),
    ptr: &Operand,
    offset: u64,
    alloc: &Assignment,
) {
    let m = addr(code, ptr, offset, LHS, alloc);
    load_at::<C>(code, ty, r, m, alloc);
}

/// `*(width *)m = val`, where `m` was formed with [`RHS`] and [`TMP`]
/// only, so the value may still ride [`LHS`]. A constant that fits a
/// sign-extended immediate goes to memory without a register, an f64
/// constant as its bits.
fn store_at<C: Isa>(code: &mut Vec<u8>, val: &Operand, w32: bool, m: Mem, alloc: &Assignment) {
    let bits = match val {
        Operand::ConstF64(c) => Some(c.to_bits() as i64),
        _ => const_word(val),
    };
    if let Some(c) = bits.and_then(|c| i32::try_from(c).ok()) {
        put(
            code,
            if w32 {
                mov32_mi(m, c as u32)
            } else {
                mov_mi32(m, c)
            },
        );
        return;
    }
    if let Operand::Value(v) = val
        && let Reg::Fpr(_) | Reg::SpillFpr(_) = alloc.of(*v)
    {
        let x = xmm_in(code, val, C::FLHS, LHS, alloc);
        put(code, movsd_mx(m, x));
        return;
    }
    let rs = match bits {
        Some(c) => {
            load_const(code, LHS, c);
            LHS
        }
        None => gpr_in(code, val, LHS, alloc),
    };
    put(code, if w32 { mov32_mr(m, rs) } else { mov_mr(m, rs) });
}

/// `store val, ptr + offset`; `w32` stores the four bytes of an I32.
pub(super) fn store<C: Isa>(
    code: &mut Vec<u8>,
    val: &Operand,
    (ptr, offset): (&Operand, u64),
    w32: bool,
    alloc: &Assignment,
) {
    let m = addr(code, ptr, offset, RHS, alloc);
    store_at::<C>(code, val, w32, m, alloc);
}

/// `[base + idx * scale]`, a constant index folded into the
/// displacement: `base` rides `b` and the index `i`.
fn indexed(
    code: &mut Vec<u8>,
    (base, idx): (&Operand, &Operand),
    scale: Scale,
    (b, i): (X, X),
    alloc: &Assignment,
) -> Mem {
    let unit = 1i64 << scale as u8;
    if let Some(k) = imm32(idx).and_then(|k| i64::from(k).checked_mul(unit))
        && let Ok(k) = u64::try_from(k)
    {
        return addr(code, base, k, b, alloc);
    }
    let rb = gpr_in(code, base, b, alloc);
    let ri = gpr_in(code, idx, i, alloc);
    Mem::base_index(rb, index(ri), scale, 0)
}

/// `r = load ty, base + idx * scale` (`LoadDyn` at 1, `LoadDynScaled8`
/// at 8).
pub(super) fn load_dyn<C: Isa>(
    code: &mut Vec<u8>,
    (ty, r): (Type, ValueId),
    at: (&Operand, &Operand),
    scale: Scale,
    alloc: &Assignment,
) {
    let m = indexed(code, at, scale, (LHS, RHS), alloc);
    load_at::<C>(code, ty, r, m, alloc);
}

/// `store val, base + idx * scale`: eight bytes.
pub(super) fn store_dyn<C: Isa>(
    code: &mut Vec<u8>,
    val: &Operand,
    at: (&Operand, &Operand),
    scale: Scale,
    alloc: &Assignment,
) {
    let m = indexed(code, at, scale, (RHS, TMP), alloc);
    store_at::<C>(code, val, false, m, alloc);
}

/// `r = zext(*(u8 *)(base + idx))`, or a `u16` at `base + idx * 2`.
pub(super) fn load_narrow(
    code: &mut Vec<u8>,
    r: ValueId,
    at: (&Operand, &Operand),
    wide: bool,
    alloc: &Assignment,
) {
    let scale = if wide { Scale::X2 } else { Scale::X1 };
    let m = indexed(code, at, scale, (LHS, RHS), alloc);
    let (dst, spill) = def_gpr(alloc, r);
    put(
        code,
        if wide {
            movzx16_rm(dst, m)
        } else {
            movzx8_rm(dst, m)
        },
    );
    store_gpr(code, dst, spill);
}
