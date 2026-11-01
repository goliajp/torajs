//! A planned sibling call ([`super::sibcall`]) as code: the argument
//! setup, the epilogue and the branch to the callee.

use super::call_args::pass_args;
use super::operand::materialize_operand_gpr;
use super::sibcall::{Sibling, Target};
use super::{ModuleFacts, write_u32};
use crate::frame::FrameLayout;
use crate::isa::arm64::enc::{b_imm26, br_reg, mov_x_reg};
use crate::reg::Gpr;
use crate::regalloc::Assignment;
use crate::reloc::{CallTarget, Reloc, RelocKind};

/// Where a fn pointer waits for the `BR`: IP1 is no value's home, and
/// neither the argument setup nor the epilogue writes it.
const FN_PTR_PARK: Gpr = Gpr::X17;

/// Arguments, epilogue, then `B` to the callee with the call-site
/// relocation a `BL` would carry, or `BR` through the fn pointer.
pub(super) fn emit(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    s: &Sibling<'_>,
    alloc: &Assignment,
    facts: &ModuleFacts,
    frame: &FrameLayout,
) {
    match s.target {
        Target::Func(callee) => {
            let param_types = facts.fn_sigs.get(callee.0 as usize).map(Vec::as_slice);
            pass_args(bytes, s.args, alloc, param_types);
            frame.emit_epilogue(bytes);
            relocs.push(Reloc {
                byte_offset: bytes.len() as u32,
                kind: RelocKind::CallSite {
                    target: CallTarget::Func(callee),
                },
            });
            write_u32(bytes, b_imm26(0));
        }
        Target::Ptr(fn_ptr) => {
            // parked first: its home may be an argument register the
            // setup overwrites, or a callee-saved one the epilogue does
            let r = materialize_operand_gpr(bytes, fn_ptr, FN_PTR_PARK, alloc);
            if r != FN_PTR_PARK {
                write_u32(bytes, mov_x_reg(FN_PTR_PARK, r));
            }
            pass_args(bytes, s.args, alloc, None);
            frame.emit_epilogue(bytes);
            write_u32(bytes, br_reg(FN_PTR_PARK));
        }
    }
}
