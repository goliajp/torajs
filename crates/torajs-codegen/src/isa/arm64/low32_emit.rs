//! The shrunk instructions of [`super::low32`] as code.

use torajs_core::ssa::{Inst, Operand};

use super::low32::{Low32, Shrunk};
use super::operand::materialize_operand_gpr;
use super::{OP_SCRATCH_LHS, OP_SCRATCH_RESULT_GPR, write_def_spill_gpr, write_u32};
use crate::isa::arm64::enc::sxtw_x_w;
use crate::regalloc::Assignment;

impl Low32 {
    /// True when the instruction at `at` was emitted here (shrunk, or
    /// absorbed into the group a later instruction emits).
    pub(super) fn emit(
        &self,
        bytes: &mut Vec<u8>,
        at: (u32, u32),
        inst: &Inst,
        alloc: &Assignment,
        jscvt: bool,
    ) -> bool {
        let Some(shrunk) = self.at.as_ref().and_then(|m| m.get(&at)) else {
            return false;
        };
        match *shrunk {
            Shrunk::Absorbed => {}
            Shrunk::Sxtw(x) => emit_sxtw(bytes, inst, &x, alloc),
            Shrunk::WConvert(x) => super::cast::emit_si_to_fp(bytes, inst, &x, alloc, true),
            Shrunk::Bare(src) => {
                super::toint32::emit_fp_to_int32(bytes, inst, &src, alloc, (false, jscvt))
            }
        }
        true
    }
}

/// `sxtw dst, w(x)` for the pair ending in `inst`.
fn emit_sxtw(bytes: &mut Vec<u8>, inst: &Inst, x: &Operand, alloc: &Assignment) {
    let r = inst.result.expect("ashr has a result");
    let (dst, spill_off) = alloc.def_gpr(r, OP_SCRATCH_RESULT_GPR);
    let rx = materialize_operand_gpr(bytes, x, OP_SCRATCH_LHS, alloc);
    write_u32(bytes, sxtw_x_w(dst, rx));
    write_def_spill_gpr(bytes, spill_off, dst);
}
