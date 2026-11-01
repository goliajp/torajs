//! AArch64 under the Apple ARM64 function calling convention (AAPCS64
//! with Apple's platform deviations).

mod arr_push_emit;
pub(crate) mod binop;
pub(crate) mod bittest;
mod block_insts;
mod body_emit;
mod box_any;
mod brfuse_emit;
mod call;
pub(crate) mod call_args;
mod call_carry;
mod cast;
mod cell_emit;
mod cmp;
mod cond_flags;
mod ctpop_range_sum;
pub mod enc;
mod entry;
mod frame;
mod fusions_emit;
mod global_access_emit;
mod inline_sites {
    use crate::compile::inline_sites::str_append_substr;

    pub(super) mod promise_then_emit;
    pub(super) mod str_append_substr_emit;
}
mod inline_sites_emit;
mod inst;
mod landing_emit;
mod low32_emit;
mod mem;
pub(crate) mod operand;
mod pin_reg_emit;
mod rc;
pub(crate) mod rc_dec;
mod refs;
mod regs;
pub(crate) mod selinc;
mod sibcall_emit;
pub(crate) mod slot;
pub(crate) mod store_pair;
mod str_append_emit;
mod substr_drop_emit;
mod terminator;
mod throw_reg_emit;
mod vec;

pub use regs::Enc;

use torajs_core::ssa::{FuncId, Function, TargetFacts};

use super::Isa;
use crate::CompiledFunction;
use crate::compile::pin_reg::PinRole;
use crate::compile::throw_reg::Role;
use crate::compile::{EmittedBody, ModuleFacts, compile_function, compile_function_at_with_loops};
use crate::compile::{
    brfuse, cell, fusions, global_access, landing, loop_ranges, low32, pin_reg, sibcall,
    str_append, substr_drop, terminator_plan, throw_reg, throw_reg_zero,
};
#[cfg(test)]
use crate::compile::{compile_function_with, test_fixtures};
use crate::frame::FrameLayout;
use crate::reg::{Fpr, Gpr};
use crate::regalloc::Assignment;
use body_emit::emit_body;
use terminator::{BranchFixup, BranchKind, Fixups};

pub use binop::{emit_binop, emit_ctpop, emit_cttz, emit_neg};
pub use call::{emit_call, emit_call_indirect};
pub use cast::{
    emit_bitcast_f64_to_i64, emit_bitcast_i64_to_f64, emit_fp_to_int32, emit_fp_to_si,
    emit_int_to_ptr, emit_ptr_to_int, emit_si_to_fp, emit_trunc_i64_to_bool, emit_zext_bool_to_i64,
    emit_zext_i32_to_i64,
};
pub use cmp::{emit_fcmp, emit_icmp};
pub use ctpop_range_sum::emit_ctpop_range_sum;
pub use mem::{
    emit_alloca, emit_load, emit_load_dyn, emit_load_dyn_scaled8, emit_load_u8_dyn,
    emit_load_u16_dyn, emit_store, emit_store_dyn, emit_store_dyn_scaled8,
};
pub use operand::{
    emit_copy, materialize_const_i64, materialize_operand_fpr, materialize_operand_gpr,
};
pub use refs::{
    emit_boxed_entry_addr, emit_fn_addr, emit_global_ref, emit_static_str_ref, emit_string_ref,
};

/// Operand scratch GPRs, the ISA's reserved ones — sub-modules use these to materialize int
/// constants (`materialize_const_i64`) and arrange operands.
pub(crate) const OP_SCRATCH_LHS: Gpr = Arm64::RESERVED_OP_SCRATCH[0];
pub(crate) const OP_SCRATCH_RHS: Gpr = Arm64::RESERVED_OP_SCRATCH[1];
/// Tertiary GPR scratch for compound ops (e.g. SREM = SDIV+MSUB).
pub(crate) const OP_SCRATCH_TMP: Gpr = Arm64::RESERVED_OP_SCRATCH[2];
/// LS-3 spill-result scratch (GPR). When `Assignment::def_gpr`
/// returns `(scratch, Some(off))`, the emitter writes its result
/// into `OP_SCRATCH_RESULT_GPR` and then `STR scratch, [SP, #off]`.
/// A reserved scratch (`Isa::RESERVED_OP_SCRATCH`), so the allocator
/// never hands it to a live SSA value.
pub(crate) const OP_SCRATCH_RESULT_GPR: Gpr = Arm64::RESERVED_OP_SCRATCH[3];
/// FPR scratches for FP-side operand materialization.
pub(crate) const FP_SCRATCH_LHS: Fpr = Arm64::FP_RESERVED_OP_SCRATCH[0];
pub(crate) const FP_SCRATCH_RHS: Fpr = Arm64::FP_RESERVED_OP_SCRATCH[1];
/// LS-3 spill-result scratch (FPR). Mirror of `OP_SCRATCH_RESULT_GPR`
/// for f64 defs, from `Isa::FP_RESERVED_OP_SCRATCH`.
pub(crate) const FP_SCRATCH_RESULT: Fpr = Arm64::FP_RESERVED_OP_SCRATCH[2];

pub(crate) fn write_u32(bytes: &mut Vec<u8>, word: u32) {
    bytes.extend_from_slice(&word.to_le_bytes());
}

/// LS-3 def-side spill: if `spill_off` is `Some(off)`, emit
/// `STR scratch, [SP, #off]` — the result of the just-emitted
/// instruction was written into `scratch` because the SSA value's
/// allocator slot is a `Reg::SpillGpr`. No-op when the value lives
/// in a real GPR (`spill_off == None`).
pub(crate) fn write_def_spill_gpr(bytes: &mut Vec<u8>, spill_off: Option<u32>, scratch: Gpr) {
    if let Some(off) = spill_off {
        slot::sp_str_x(bytes, scratch, off);
    }
}

/// FPR-class mirror of [`write_def_spill_gpr`].
pub(crate) fn write_def_spill_fpr(bytes: &mut Vec<u8>, spill_off: Option<u32>, scratch: Fpr) {
    if let Some(off) = spill_off {
        slot::sp_str_d(bytes, scratch, off);
    }
}

#[derive(Copy, Clone, Default, Debug)]
pub struct Arm64;

impl Isa for Arm64 {
    /// x0..x7; x0 holds the integer / pointer return value.
    const ARG: &'static [Gpr] = &[
        Gpr::X0,
        Gpr::X1,
        Gpr::X2,
        Gpr::X3,
        Gpr::X4,
        Gpr::X5,
        Gpr::X6,
        Gpr::X7,
    ];

    /// X9-X11 back `OP_SCRATCH_{LHS,RHS,TMP}` in `compile`; X12 is
    /// `OP_SCRATCH_RESULT_GPR`: when a def's allocator slot is a
    /// `Reg::SpillGpr(off)`, the emitter writes the result into X12
    /// then STR X12, [SP, #off]. X12 must stay out of the allocator
    /// pool, or a live SSA value could alias it at the moment the
    /// STR-spill executes.
    const RESERVED_OP_SCRATCH: &'static [Gpr] = &[Gpr::X9, Gpr::X10, Gpr::X11, Gpr::X12];

    /// Per AAPCS64 §6.1.1 these are *temporary* registers.
    ///
    /// X13-X15, then X8 and the argument registers X7..X1: X9-X12 are
    /// `RESERVED_OP_SCRATCH`, X0 is the return lane, and X16/X17
    /// (IP0/IP1) are conservatively excluded because the static linker
    /// may clobber them in a branch-island veneer (Apple ARM64 ABI
    /// §3.2.4). An argument register is only ever written by a call's
    /// argument setup, which places every lane as one parallel copy
    /// (`compile::call_args`), so a value there that dies at the call
    /// is read before it is overwritten. A parameter that stays in its
    /// argument register holds it for its whole interval
    /// (`Sweep::claim`).
    const CALLER_SAVED_SCRATCH: &'static [Gpr] = &[
        Gpr::X13,
        Gpr::X14,
        Gpr::X15,
        Gpr::X8,
        Gpr::X7,
        Gpr::X6,
        Gpr::X5,
        Gpr::X4,
        Gpr::X3,
        Gpr::X2,
        Gpr::X1,
    ];

    /// AAPCS64 §6.1.1 guarantees these survive a call; the frame saves
    /// the used subset in its callee-save area (`frame::FrameLayout`).
    /// X19-X28 are the full callee-saved GPR range; X18 is
    /// platform-reserved (Apple ARM64 ABI §3.2.6) and X29/X30 are
    /// FP/LR (saved by the standard prologue STP).
    const CALLEE_SAVED_SCRATCH: &'static [Gpr] = &[
        Gpr::X19,
        Gpr::X20,
        Gpr::X21,
        Gpr::X22,
        Gpr::X23,
        Gpr::X24,
        Gpr::X25,
        Gpr::X26,
        Gpr::X27,
        Gpr::X28,
    ];

    /// v0..v7; `v0` (`d0`) holds the f64 return value.
    const FP_ARG: &'static [Fpr] = &[
        Fpr::V0,
        Fpr::V1,
        Fpr::V2,
        Fpr::V3,
        Fpr::V4,
        Fpr::V5,
        Fpr::V6,
        Fpr::V7,
    ];

    /// - `V16` = `FP_SCRATCH_LHS`,
    /// - `V17` = `FP_SCRATCH_RHS`,
    /// - `V18` = `FP_SCRATCH_RESULT` (when a def's allocator slot is
    ///   `Reg::SpillFpr(off)`, the emitter writes into V18 then
    ///   `STR d18, [SP, #off]`).
    const FP_RESERVED_OP_SCRATCH: &'static [Fpr] = &[Fpr::V16, Fpr::V17, Fpr::V18];

    /// `v8..v15` are callee-saved (low 64 bits only — AAPCS64 §5.1.2);
    /// `v19..v31` are caller-saved and available to the allocator.
    const FP_CALLER_SAVED_SCRATCH: &'static [Fpr] = &[
        Fpr::V19,
        Fpr::V20,
        Fpr::V21,
        Fpr::V22,
        Fpr::V23,
        Fpr::V24,
        Fpr::V25,
        Fpr::V26,
        Fpr::V27,
        Fpr::V28,
        Fpr::V29,
        Fpr::V30,
        Fpr::V31,
    ];

    /// AAPCS64 §5.1.2 makes only the *low 64 bits* of V8-V15
    /// callee-saved. torajs uses the D (64-bit) view exclusively for
    /// `f64`, so a D-form save/restore preserves everything it touches.
    const FP_CALLEE_SAVED_SCRATCH: &'static [Fpr] = &[
        Fpr::V8,
        Fpr::V9,
        Fpr::V10,
        Fpr::V11,
        Fpr::V12,
        Fpr::V13,
        Fpr::V14,
        Fpr::V15,
    ];

    const RET: Gpr = Gpr::X0;
    const FP_RET: Fpr = Fpr::V0;

    const THROW_REG: Gpr = Gpr::X21;

    const PIN_LEN: Gpr = Gpr::X27;
    const PIN_DATA: Gpr = Gpr::X28;
    const PIN_SCALARS: &'static [Gpr] = &[Gpr::X26, Gpr::X25];

    // tr build's entry wrapper sets FPCR.DN before the program runs
    const FACTS: TargetFacts = TargetFacts {
        pin_scalars: Self::PIN_SCALARS.len() as u8,
        fp_default_nan: true,
    };

    // compile_with_role is the only caller: inlined there, the retry
    // keeps the shape it had before it moved here
    #[inline(always)]
    fn emit_function(
        func: &Function,
        alloc: &Assignment,
        facts: &ModuleFacts,
        frame: &FrameLayout,
        roles: (Role, PinRole),
    ) -> EmittedBody {
        // a TBZ / TBNZ that cannot reach its target: emit again without
        // them; a conditional branch that cannot (a body past 1 MiB): emit
        // again with every one in the long form
        emit_body(func, alloc, facts, frame, roles, (true, false))
            .or_else(|| emit_body(func, alloc, facts, frame, roles, (false, false)))
            .or_else(|| emit_body(func, alloc, facts, frame, roles, (false, true)))
            .expect("with long conditional branches every displacement fits")
    }

    fn compile_module_function(
        func: &Function,
        id: FuncId,
        facts: &ModuleFacts,
    ) -> (CompiledFunction, Vec<(u32, u32)>) {
        compile_function_at_with_loops::<Self>(func, id, facts)
    }

    fn compile_function(func: &Function) -> CompiledFunction {
        compile_function::<Self>(func)
    }
}

#[cfg(test)]
mod tests;
