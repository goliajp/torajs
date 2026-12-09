//! Plain (unfused) Select lowering state: which `cmp v, #0` NZCV still
//! holds, so the next Select on the same condition value skips its own
//! compare; and the XZR source for a zero constant arm.
//!
//! The memo lives for one basic block (a block start can be reached
//! with any flags). It is checked against the words emitted since the
//! recorded compare rather than against instruction kinds, so a fused
//! compare, a call, an inline helper loop or a spill sequence that
//! happens to land between two Selects invalidates it on its own.
//!
//! One compare feeds at most `MAX_READERS` selects. On mandelbrot's
//! masked lanes (`cmp go, #0` then fcsel, fcsel, csel) letting all three
//! read one compare cost 2-4% more cycles in every one of 16 code-layout
//! phases although it retired 17% fewer instructions; two readers per
//! compare ran no slower than one in any phase.

use torajs_core::ssa::{Inst, InstKind, Operand, ValueId};

use super::operand::materialize_operand_gpr;
use super::write_u32;
use crate::isa::arm64::enc::cmp_imm;
use crate::reg::Gpr;
use crate::regalloc::Assignment;

const MAX_READERS: u32 = 2;

#[derive(Default)]
pub(super) struct CondFlags {
    /// the condition value, the byte offset right after its `cmp #0`,
    /// and how many selects have read that compare
    held: Option<(ValueId, usize, u32)>,
}

impl CondFlags {
    /// Emit `inst` if it is a Select; false leaves it to the caller.
    pub(super) fn emit_select(
        &mut self,
        bytes: &mut Vec<u8>,
        inst: &Inst,
        alloc: &Assignment,
    ) -> bool {
        let is_select = matches!(inst.kind, InstKind::Select(..));
        if is_select {
            super::cmp::emit_select(bytes, inst, alloc, self);
        }
        is_select
    }

    /// `cmp cond, #0`, skipped when NZCV already holds it.
    pub(super) fn compare_zero(
        &mut self,
        bytes: &mut Vec<u8>,
        cond: &Operand,
        scratch: Gpr,
        alloc: &Assignment,
    ) {
        if let Operand::Value(v) = cond
            && self.holds(bytes, *v)
            && let Some((_, _, readers)) = &mut self.held
        {
            *readers += 1;
            return;
        }
        let rc = materialize_operand_gpr(bytes, cond, scratch, alloc);
        write_u32(bytes, cmp_imm(rc, 0));
        self.held = match cond {
            Operand::Value(v) => Some((*v, bytes.len(), 1)),
            _ => None,
        };
    }

    /// True when NZCV still holds `cmp v, #0` and may take another
    /// reader: the last compare recorded was on `v`, has fewer than
    /// `MAX_READERS` readers, and every word emitted since leaves NZCV
    /// alone.
    fn holds(&self, bytes: &[u8], v: ValueId) -> bool {
        let Some((held, end, readers)) = self.held else {
            return false;
        };
        held == v
            && readers < MAX_READERS
            && bytes[end..]
                .as_chunks::<4>()
                .0
                .iter()
                .all(|w| keeps_nzcv(u32::from_le_bytes(*w)))
    }
}

/// The encodings a Select's operand reloads, constant materialization,
/// result spill and value copies produce, none of which writes NZCV.
/// Anything else (compares, flag-setting arithmetic, branches, calls)
/// is treated as a writer.
fn keeps_nzcv(w: u32) -> bool {
    const KEEPERS: [(u32, u32); 9] = [
        (0x3FE0_0000, 0x1A80_0000), // CSEL / CSINC / CSINV / CSNEG
        (0xFF20_0C00, 0x1E20_0C00), // FCSEL
        (0x1F80_0000, 0x1280_0000), // MOVN / MOVZ / MOVK
        (0x7F20_0000, 0x2A00_0000), // ORR (shifted register), MOV Xd, Xm
        (0x7F80_0000, 0x3200_0000), // ORR (immediate)
        (0x7F80_0000, 0x1100_0000), // ADD (immediate), the far-slot base
        (0xFFFE_FC00, 0x9E66_0000), // FMOV Xd, Dn / FMOV Dd, Xn
        (0xBFE0_FC00, 0x0EA0_1C00), // ORR Vd, Vn, Vn (MOV Dd, Dn)
        (0xFB80_0000, 0xF900_0000), // LDR / STR Xt|Dt, [Xn, #imm12]
    ];
    KEEPERS.iter().any(|&(mask, val)| w & mask == val)
}

/// A GPR Select arm: XZR for a zero constant (CSEL reads register 31
/// as zero), else the operand materialized into `scratch`.
pub(super) fn select_arm_gpr(
    bytes: &mut Vec<u8>,
    op: &Operand,
    scratch: Gpr,
    alloc: &Assignment,
) -> Gpr {
    match op {
        Operand::ConstI64(0)
        | Operand::ConstI32(0)
        | Operand::ConstBool(false)
        | Operand::ConstPtrNull => Gpr::XZR,
        _ => materialize_operand_gpr(bytes, op, scratch, alloc),
    }
}

#[cfg(test)]
#[path = "cond_flags_tests.rs"]
mod tests;
