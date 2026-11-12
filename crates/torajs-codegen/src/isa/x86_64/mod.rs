//! x86-64 under the System V AMD64 calling convention (System V
//! Application Binary Interface, AMD64 Architecture Processor
//! Supplement, §3.2).
//!
//! The register pools, the frame, the terminators, the instructions
//! that compute in registers and memory, calls and sibling calls,
//! rip-relative symbol addresses, reference counting and NaN-box
//! encoding are in place;
//! vectors and the throw register and pin machinery are not, so
//! [`X86_64::emit_function`] reports a function that needs one as
//! [`Unsupported`], and the compile entries ([`Complete`]) plan no
//! throw register, pin or inline intrinsic for any function.
//!
//! The emitters read the calling convention (argument and return
//! registers, callee-saved pools, floating-point scratch, lane
//! counting, home area) through the [`Isa`] they are instantiated with:
//! [`X86_64`] is System V, [`X86_64Win64`] Microsoft x64 (win64.rs).

mod body;
mod box_any;
#[cfg(test)]
mod box_any_tests;
#[cfg(test)]
mod branch_tests;
mod call;
mod call_args;
#[cfg(test)]
mod call_frame_tests;
#[cfg(test)]
mod call_mixed_tests;
#[cfg(test)]
mod call_ret_tests;
#[cfg(test)]
mod call_target_tests;
#[cfg(test)]
mod call_tests;
mod cast;
#[cfg(test)]
mod cast_tests;
mod cmp;
#[cfg(test)]
mod cmp_tests;
#[cfg(test)]
mod div_tests;
#[cfg(test)]
mod entry_tests;
#[cfg(test)]
mod fp_tests;
mod frame;
pub(crate) use frame::CHKSTK_SYM;
#[cfg(test)]
mod frame_tests;
mod inst;
mod int;
#[cfg(test)]
mod int_tests;
mod mem;
#[cfg(test)]
mod mem_tests;
mod operand;
#[cfg(test)]
mod overlap_tests;
mod pop;
#[cfg(test)]
mod pop_tests;
mod rc;
mod rc_dec;
#[cfg(test)]
mod rc_tests;
mod refs;
#[cfg(test)]
mod refs_tests;
mod regs;
mod sibcall;
#[cfg(test)]
mod sibcall_tests;
#[cfg(test)]
mod tests;
mod unwind;
#[cfg(test)]
mod unwind_tests;
mod win64;
#[cfg(test)]
mod win64_tests;

pub use win64::X86_64Win64;

use torajs_core::ssa::{BlockId, FuncId, Function, Module, TargetFacts};

use super::{Complete, Isa};
use crate::compile::pin_reg::PinRole;
use crate::compile::throw_reg::Role;
use crate::compile::{EmittedBody, ModuleFacts, WithLoops, compile_function_at_with_loops};
use crate::frame::FrameLayout;
use crate::reg::{Fpr, Gpr};
use crate::regalloc::Assignment;

#[derive(Copy, Clone, Default, Debug)]
pub struct X86_64;

/// What the x86-64 emitters do not cover yet, and where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsupported {
    /// Instruction `index` of block `block`.
    Inst { block: BlockId, index: usize },
    /// A parameter entry move the emitters do not cover.
    ParamEntry,
    /// A pin cluster's entry loads.
    PinEntry,
    /// A function that signals a throw through the throw register or
    /// reads one back after a call.
    ThrowRole,
}

#[cfg(test)]
impl X86_64 {
    /// `func` compiled on its own, outside any module, or the first
    /// thing in it the emitters do not cover.
    pub(crate) fn compile_function(
        func: &Function,
    ) -> Result<crate::CompiledFunction, Unsupported> {
        compile_alone::<Self>(func)
    }
}

/// [`X86_64::compile_function`] under convention `C`.
#[cfg(test)]
pub(crate) fn compile_alone<C: Isa<Unsupported = Unsupported>>(
    func: &Function,
) -> Result<crate::CompiledFunction, Unsupported> {
    let alloc = crate::linear_scan::allocate_linear_scan_with::<C>(func, Default::default());
    let facts = ModuleFacts::default();
    crate::compile::compile_with_role::<C>(func, alloc, &facts, Default::default()).map(|(c, _)| c)
}

// Nothing arrives in, or leaves through, a register outside the pools
// the allocator knows; rax, rcx and rdx are reserved scratch and also
// the return and third and fourth argument registers, which the
// allocator moves out of (see `Isa`). The throw and pin registers
// come out of the callee-saved pool, and no pool holds a return
// register; xmm1-xmm7 are argument and pool registers at once, as
// rdi, rsi, r8 and r9 are.
const _: () = {
    use super::{fpr_mask, gpr_mask};
    let reserved = gpr_mask(X86_64::RESERVED_OP_SCRATCH);
    let callee = gpr_mask(X86_64::CALLEE_SAVED_SCRATCH);
    assert!(reserved & gpr_mask(X86_64::CALLER_SAVED_SCRATCH) == 0);
    assert!(reserved & callee == 0);
    assert!(gpr_mask(X86_64::CALLER_SAVED_SCRATCH) & callee == 0);
    assert!(gpr_mask(X86_64::ARG) & callee == 0);
    let fp_reserved = fpr_mask(X86_64::FP_RESERVED_OP_SCRATCH);
    assert!(fp_reserved & fpr_mask(X86_64::FP_CALLER_SAVED_SCRATCH) == 0);
    assert!(fpr_mask(X86_64::FP_ARG) & fp_reserved == 0);
    assert!(fpr_mask(&[X86_64::FP_RET]) & fp_reserved == 0);
    let roles = gpr_mask(&[X86_64::THROW_REG, X86_64::PIN_LEN, X86_64::PIN_DATA]);
    assert!(roles & callee == roles);
    let ret = gpr_mask(&[X86_64::RET]);
    assert!(ret & (gpr_mask(X86_64::CALLER_SAVED_SCRATCH) | callee) == 0);
    let fp_ret = fpr_mask(&[X86_64::FP_RET]);
    let fp_pools =
        fpr_mask(X86_64::FP_CALLER_SAVED_SCRATCH) | fpr_mask(X86_64::FP_CALLEE_SAVED_SCRATCH);
    assert!(fp_ret & fp_pools == 0);
};

impl Isa for X86_64 {
    /// rdi, rsi, rdx, rcx, r8, r9 (§3.2.3).
    const ARG: &'static [Gpr] = &[Gpr::RDI, Gpr::RSI, Gpr::RDX, Gpr::RCX, Gpr::R8, Gpr::R9];

    const RET: Gpr = Gpr::RAX;

    /// rax and rdx are the fixed operands of division and of the wide
    /// multiply, cl the count of a variable shift; r11 stages a result
    /// bound for a spill slot.
    const RESERVED_OP_SCRATCH: &'static [Gpr] = &[Gpr::RAX, Gpr::RCX, Gpr::RDX, Gpr::R11];

    /// r10, then the argument registers that are not reserved scratch.
    const CALLER_SAVED_SCRATCH: &'static [Gpr] = &[Gpr::R10, Gpr::R9, Gpr::R8, Gpr::RSI, Gpr::RDI];

    /// rbx, rbp, rsp and r12-r15 are preserved across a call (§3.2.1);
    /// rbp is the frame pointer. r15 and r13 first: r14 and rbx hold a
    /// pin cluster's words and r12 the throw register when a function
    /// has those roles, which take them out of its pool.
    const CALLEE_SAVED_SCRATCH: &'static [Gpr] =
        &[Gpr::R15, Gpr::R13, Gpr::R14, Gpr::RBX, Gpr::R12];

    /// xmm0-xmm7 (§3.2.3).
    const FP_ARG: &'static [Fpr] = &[
        Fpr::XMM0,
        Fpr::XMM1,
        Fpr::XMM2,
        Fpr::XMM3,
        Fpr::XMM4,
        Fpr::XMM5,
        Fpr::XMM6,
        Fpr::XMM7,
    ];

    const FP_RET: Fpr = Fpr::XMM0;

    /// Each class counts its own arguments (§3.2.3), and nothing is
    /// reserved below the stack arguments.
    const ARG_BY_POSITION: bool = false;
    const SHADOW_BYTES: u32 = 0;

    const FP_RESERVED_OP_SCRATCH: &'static [Fpr] = &[Fpr::XMM13, Fpr::XMM14, Fpr::XMM15];

    /// xmm8-xmm12, then the argument registers but xmm0, the return
    /// register, as on the integer side.
    const FP_CALLER_SAVED_SCRATCH: &'static [Fpr] = &[
        Fpr::XMM8,
        Fpr::XMM9,
        Fpr::XMM10,
        Fpr::XMM11,
        Fpr::XMM12,
        Fpr::XMM7,
        Fpr::XMM6,
        Fpr::XMM5,
        Fpr::XMM4,
        Fpr::XMM3,
        Fpr::XMM2,
        Fpr::XMM1,
    ];

    /// System V preserves no xmm register across a call (§3.2.1).
    const FP_CALLEE_SAVED_SCRATCH: &'static [Fpr] = &[];
    const FP_SAVE_BYTES: u32 = 0;

    /// Never a base register, so the SIB byte r12 needs as one is never
    /// paid.
    const THROW_REG: Gpr = Gpr::R12;

    const PIN_LEN: Gpr = Gpr::R14;
    const PIN_DATA: Gpr = Gpr::RBX;
    const PIN_SCALARS: &'static [Gpr] = &[];

    // SSE has no default-NaN mode: an operation on one NaN returns it
    const FACTS: TargetFacts = TargetFacts {
        pin_scalars: 0,
        fp_default_nan: false,
        jscvt: false,
        // the emitters cover neither yet
        vectors: false,
        pins: false,
    };

    type Unsupported = Unsupported;

    fn emit_function(
        func: &Function,
        alloc: &Assignment,
        facts: &ModuleFacts,
        frame: &FrameLayout,
        (role, pin): (Role, PinRole),
    ) -> Result<EmittedBody, Unsupported> {
        if role.signals || role.reads {
            return Err(Unsupported::ThrowRole);
        }
        body::emit::<Self>(func, alloc, facts, frame, (role, pin.is_entry()))
    }
}

impl Complete for X86_64 {
    /// No throw register, pin or inline-intrinsic plan: the emitters
    /// cover none of them, and a function is correct without them.
    fn module_facts(module: &Module) -> ModuleFacts {
        (ModuleFacts::unplanned(module).with_in_slots::<Self>(module)).with_pops::<Self>(module)
    }

    fn compile_module_function(
        func: &Function,
        id: FuncId,
        facts: &ModuleFacts,
    ) -> Result<WithLoops, Unsupported> {
        compile_function_at_with_loops::<Self>(func, id, facts)
    }
}
