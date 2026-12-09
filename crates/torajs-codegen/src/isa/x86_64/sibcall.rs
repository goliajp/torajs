//! A planned sibling call (compile/sibcall.rs) as x86-64 code: the
//! arguments in their System V registers, the epilogue, then `jmp` in
//! place of `call` + `ret`. The epilogue leaves rsp on the return
//! address this function was entered with, so the callee finds the
//! stack as a `call` from this function's caller would leave it and
//! returns straight there.

use torajs_core::ssa::id_hash::HashMap;
use torajs_core::ssa::{Block, Function, Operand, Type};
use torajs_x86::{Gpr as X, jmp_r};

use super::frame::{epilogue, in_slot_base, put};
use super::operand::{gpr_in, mov_if};
use super::regs::gpr;
use super::{X86_64, call_args, pop};
use crate::compile::ModuleFacts;
use crate::compile::sibcall::{self, Sibling, Target};
use crate::compile::throw_reg::Role;
use crate::frame::FrameLayout;
use crate::isa::Isa;
use crate::regalloc::Assignment;
use crate::reloc::AsmReloc as Reloc;

/// Where a fn pointer waits for the `jmp`: no value's home, and
/// neither the argument setup (call_args.rs) nor the epilogue writes
/// it.
const FN_PTR_PARK: X = gpr(X86_64::RESERVED_OP_SCRATCH[3]);

/// Each block's sibling call, by layout index.
pub(super) fn plan<'a, C: Isa>(
    func: &'a Function,
    alloc: &Assignment,
    (facts, role): (&ModuleFacts, Role),
    frame: &FrameLayout,
) -> Vec<Option<Sibling<'a>>> {
    let by_id: HashMap<u32, &Block> = func.blocks.iter().map(|b| (b.id.0, b)).collect();
    let vector = |op: &Operand| matches!(op, Operand::Value(v) if matches!(func.value_type(*v), Type::Vec(_)));
    (func.blocks.iter())
        .map(|b| {
            sibcall::plan::<C>(func, b, &by_id, alloc, (facts, role, frame.in_slots))
                .filter(|s| !s.args.iter().any(vector))
        })
        .collect()
}

/// Arguments, epilogue, then `jmp rel32` to the callee with the
/// call-site relocation a `call` would carry, or `jmp` through the fn
/// pointer. Stack arguments go to this function's own incoming slots,
/// which become the callee's once the epilogue has run; when this
/// function or the callee releases its own stack arguments, the frame
/// moves instead (pop.rs).
pub(super) fn emit<C: Isa>(
    (code, relocs): (&mut Vec<u8>, &mut Vec<Reloc>),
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
    let base = if moved {
        C::SHADOW_BYTES
    } else {
        in_slot_base::<C>(frame)
    };
    let leave = |code: &mut Vec<u8>| {
        if moved {
            pop::move_frame::<C>(code, frame, pops);
        } else {
            epilogue::<C>(frame, code);
        }
    };
    match s.target {
        Target::Func(callee) => {
            let param_types = facts.fn_sigs.get(callee.0 as usize);
            call_args::pass::<C>(code, (s.args, base), alloc, param_types);
            leave(code);
            pop::jmp_to::<C>(code, relocs, (callee, pops));
        }
        Target::Ptr(fn_ptr) => {
            // parked first: its home may be an argument register the
            // setup overwrites, or a callee-saved one the epilogue does
            let r = gpr_in(code, fn_ptr, FN_PTR_PARK, alloc);
            mov_if(code, FN_PTR_PARK, r);
            call_args::pass::<C>(code, (s.args, base), alloc, None);
            leave(code);
            put(code, jmp_r(FN_PTR_PARK));
        }
    }
}
