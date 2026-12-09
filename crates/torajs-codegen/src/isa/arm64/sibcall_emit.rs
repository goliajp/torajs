//! A planned sibling call ([`super::sibcall`]) as code: the argument
//! setup, the epilogue and the branch to the callee. Stack arguments
//! go to this function's own incoming slots, which become the
//! callee's once the epilogue has run; when this function or the
//! callee releases its own stack arguments, the frame moves instead
//! (pop.rs).

use super::call_args::pass_args;
use super::entry::in_slot_base;
use super::operand::materialize_operand_gpr;
use super::pop;
use super::sibcall::{Sibling, Target};
use super::{ModuleFacts, write_u32};
use crate::frame::FrameLayout;
use crate::isa::arm64::enc::{b_imm26, br_reg, mov_x_reg};
use crate::reg::Gpr;
use crate::regalloc::Assignment;
use crate::reloc::{AsmCallTarget as CallTarget, AsmReloc as Reloc, AsmRelocKind as RelocKind};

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
    let pops = match s.target {
        Target::Func(callee) => facts.pops(callee),
        Target::Ptr(_) => 0,
    };
    // a moved frame takes the stack arguments from the outgoing area
    let moved = frame.pops > 0 || pops > 0;
    let base = if moved { 0 } else { in_slot_base(frame) };
    let leave = |bytes: &mut Vec<u8>| {
        if moved {
            pop::move_frame(bytes, frame, pops);
        } else {
            frame.emit_epilogue(bytes);
        }
    };
    match s.target {
        Target::Func(callee) => {
            let param_types = facts.fn_sigs.get(callee.0 as usize);
            pass_args(bytes, (s.args, base), alloc, param_types);
            leave(bytes);
            relocs.push(Reloc {
                byte_offset: bytes.len() as u32,
                kind: RelocKind::CallSite {
                    target: CallTarget::Func(callee),
                },
            });
            // past the C entry of a callee that releases its own
            let to = if pops > 0 { pop::to_body(pops) } else { 0 };
            write_u32(bytes, b_imm26(to));
        }
        Target::Ptr(fn_ptr) => {
            // parked first: its home may be an argument register the
            // setup overwrites, or a callee-saved one the epilogue does
            let r = materialize_operand_gpr(bytes, fn_ptr, FN_PTR_PARK, alloc);
            if r != FN_PTR_PARK {
                write_u32(bytes, mov_x_reg(FN_PTR_PARK, r));
            }
            pass_args(bytes, (s.args, base), alloc, None);
            leave(bytes);
            write_u32(bytes, br_reg(FN_PTR_PARK));
        }
    }
}
