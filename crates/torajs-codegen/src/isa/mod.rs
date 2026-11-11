//! Target instruction-set descriptions.
//!
//! The register allocator, frame builder and emitters read every
//! register-pool decision through [`Isa`], and a function's code comes
//! from its [`Isa::emit_function`]; each target supplies one
//! implementation, and the compile entries a build calls in
//! [`Complete`]: AArch64 ([`Arm64`]) emits every function, x86-64
//! ([`X86_64`] under System V, [`X86_64Win64`] under Microsoft x64)
//! reports the ones it cannot emit yet.

pub mod arm64;
mod box_const;
#[cfg(test)]
pub(crate) mod test_isa;
pub mod x86_64;

pub use arm64::Arm64;
pub use x86_64::{X86_64, X86_64Win64};

use torajs_core::ssa::{FuncId, Function, Module, TargetFacts};

use crate::compile::pin_reg::PinRole;
use crate::compile::throw_reg::Role;
use crate::compile::{EmittedBody, ModuleFacts, WithLoops};
use crate::frame::FrameLayout;
use crate::reg::{Fpr, Gpr};
use crate::regalloc::Assignment;

/// Register classes of one target's calling convention, as the
/// allocator and frame builder consume them.
///
/// The reserved scratch registers are in no other pool, and the
/// caller-saved and callee-saved pools are disjoint. An argument
/// register may also sit in the caller-saved pool: between calls it
/// can hold a value whose interval crosses none. An argument or return
/// register may also be a reserved one: the allocator then moves that
/// parameter out on entry and never parks the return value there.
///
/// That puts one obligation on [`Isa::emit_function`]: from function
/// entry until every move that takes a parameter out of a reserved
/// register has run, it writes no reserved register. In a function with
/// its prologue at entry, those are [`Assignment::param_entry_moves`],
/// emitted after the prologue (and any pin-cluster entry loads) and
/// before the stack parameters are loaded; in a shrink-wrapped one, they
/// are the plan's staging moves, emitted first thing, ahead of every
/// block. A shrink-wrapped function's frameless blocks also keep its
/// staged params in caller-saved pool registers, so the emitters write a
/// pool register only as some value's home and never use one as a fixed
/// temporary.
///
/// Pool order is the initial preference order; a register the
/// allocator frees goes back to the front of its pool and is handed
/// out again first.
pub trait Isa: Copy + Default + core::fmt::Debug + 'static {
    /// Integer argument registers in argument order. Caller-saved.
    const ARG: &'static [Gpr];

    /// Integer register that carries the integer / pointer return value.
    const RET: Gpr;

    /// Integer registers kept out of every allocator pool so the
    /// emitters can use them to materialize operands and to stage a
    /// result bound for a spill slot. A live SSA value never sits in
    /// one, so writing a constant or a spilled result there cannot
    /// clobber another value.
    ///
    /// The emitters take the roles by index: `[0]` the left operand,
    /// `[1]` the right operand, `[2]` a temporary, `[3]` the result
    /// staged for a spill slot. At least four entries.
    const RESERVED_OP_SCRATCH: &'static [Gpr];

    /// Integer registers a callee may clobber, apart from the reserved
    /// ones; argument registers may appear here too. The allocator
    /// gives them only to values whose live interval does not cross a
    /// call.
    const CALLER_SAVED_SCRATCH: &'static [Gpr];

    /// Integer registers a callee must preserve. The allocator parks
    /// call-crossing values here; a function saves and restores the
    /// subset it uses in its prologue / epilogue.
    const CALLEE_SAVED_SCRATCH: &'static [Gpr];

    /// Floating-point argument registers in argument order.
    /// Caller-saved.
    const FP_ARG: &'static [Fpr];

    /// Floating-point register that carries the `f64` return value.
    const FP_RET: Fpr;

    /// Whether an argument's position in the whole list picks its
    /// register, in [`Isa::ARG`] or [`Isa::FP_ARG`] by its class, so a
    /// double at position 1 takes the second floating-point register
    /// and leaves the second integer one unused (Microsoft x64);
    /// otherwise each class counts its own arguments (System V,
    /// AAPCS64). Either way the arguments past their registers take
    /// consecutive stack slots.
    const ARG_BY_POSITION: bool;

    /// Bytes a caller reserves at the bottom of its outgoing area, below
    /// the stack arguments, for every call (the home area of Microsoft
    /// x64); 0 under a convention without one.
    const SHADOW_BYTES: u32;

    /// Whether a frame that moves rsp down by a page or more first calls
    /// the stack probe, which touches each page on the way (Microsoft
    /// x64: the system commits the stack one guard page at a time, so
    /// skipping past the guard page faults).
    const STACK_PROBE: bool = false;

    /// Floating-point counterpart of [`Isa::RESERVED_OP_SCRATCH`], by
    /// index: `[0]` the left operand, `[1]` the right operand, `[2]` the
    /// result staged for a spill slot. At least three entries.
    const FP_RESERVED_OP_SCRATCH: &'static [Fpr];

    /// Floating-point counterpart of [`Isa::CALLER_SAVED_SCRATCH`].
    const FP_CALLER_SAVED_SCRATCH: &'static [Fpr];

    /// Floating-point counterpart of [`Isa::CALLEE_SAVED_SCRATCH`].
    const FP_CALLEE_SAVED_SCRATCH: &'static [Fpr];

    /// Bytes the save area gives each register of
    /// [`Isa::FP_CALLEE_SAVED_SCRATCH`]: the width the convention
    /// preserves, which a callee cannot narrow to the `f64` it keeps
    /// there, as its caller may hold more.
    const FP_SAVE_BYTES: u32;

    /// Callee-saved integer register in which a user function hands a
    /// pending throw back to its caller, so the probe after a call
    /// tests one register.
    const THROW_REG: Gpr;

    /// Callee-saved integer register a pin cluster keeps its pinned
    /// array's length in.
    const PIN_LEN: Gpr;

    /// Callee-saved integer register a pin cluster keeps its pinned
    /// array's data pointer in.
    const PIN_DATA: Gpr;

    /// Callee-saved integer registers of a pin cluster's scalars, by
    /// `PinWord::Scalar` index.
    const PIN_SCALARS: &'static [Gpr];

    /// What lowering and the e-graph know of this target; the lower
    /// entry writes it into the module. `pin_scalars` is the length of
    /// [`Isa::PIN_SCALARS`].
    const FACTS: TargetFacts;

    /// The allocator's register slots of [`Isa::CALLER_SAVED_SCRATCH`]:
    /// bit `n` for integer register `n`.
    ///
    /// This and the constants after it are derived from the pools
    /// above; an implementation must not override them, or the
    /// allocator's slots stop matching the registers it hands out.
    const CALLER_GPR_MASK: u64 = gpr_mask(Self::CALLER_SAVED_SCRATCH);

    /// The allocator's register slots of [`Isa::CALLEE_SAVED_SCRATCH`].
    const CALLEE_GPR_MASK: u64 = gpr_mask(Self::CALLEE_SAVED_SCRATCH);

    /// The allocator's register slots of
    /// [`Isa::FP_CALLER_SAVED_SCRATCH`]: bit `32 + n` for floating-point
    /// register `n`.
    const CALLER_FPR_MASK: u64 = fpr_mask(Self::FP_CALLER_SAVED_SCRATCH);

    /// The allocator's register slots of [`Isa::FP_CALLEE_SAVED_SCRATCH`].
    const CALLEE_FPR_MASK: u64 = fpr_mask(Self::FP_CALLEE_SAVED_SCRATCH);

    /// Whether a floating-point argument register is also a
    /// caller-saved pool register; derived like the masks above.
    const FP_ARG_IN_POOL: bool = fpr_mask(Self::FP_ARG) & Self::CALLER_FPR_MASK != 0;

    /// Whether a parameter can arrive in a reserved scratch register;
    /// derived like the masks above.
    const ARG_IN_RESERVED: bool = gpr_mask(Self::ARG) & gpr_mask(Self::RESERVED_OP_SCRATCH) != 0
        || fpr_mask(Self::FP_ARG) & fpr_mask(Self::FP_RESERVED_OP_SCRATCH) != 0;

    /// What [`Isa::emit_function`] reports for a function it cannot emit
    /// yet; `Infallible` for a target that emits every function.
    type Unsupported: core::fmt::Debug;

    /// The code of `func` under its register assignment and frame, with
    /// its relocations and the byte ranges `[start, end)` of its loops,
    /// shortest first. `roles` are the function's throw register and pin
    /// roles in its module.
    fn emit_function(
        func: &Function,
        alloc: &Assignment,
        facts: &ModuleFacts,
        frame: &FrameLayout,
        roles: (Role, PinRole),
    ) -> Result<EmittedBody, Self::Unsupported>;
}

/// The compile entries a build calls.
///
/// These are the crate's only compile entries: each target implements
/// them, rather than a default body or a public generic function, so
/// the allocator is instantiated here and the helpers it calls stay
/// private to this crate, where they can be inlined. A target whose
/// emitters do not cover a function yet reports it as its
/// [`Isa::Unsupported`]; one that covers every function has
/// `Infallible` there, and its error paths compile away.
pub trait Complete: Isa {
    /// What a function's codegen reads of `module` on this target.
    fn module_facts(module: &Module) -> ModuleFacts;

    /// Function `id` of the module `facts` describe, compiled for this
    /// target, with the byte ranges `[start, end)` of its loops,
    /// shortest first.
    fn compile_module_function(
        func: &Function,
        id: FuncId,
        facts: &ModuleFacts,
    ) -> Result<WithLoops, Self::Unsupported>;
}

const fn gpr_mask(regs: &[Gpr]) -> u64 {
    let (mut m, mut i) = (0u64, 0);
    while i < regs.len() {
        m |= 1 << regs[i].number();
        i += 1;
    }
    m
}

const fn fpr_mask(regs: &[Fpr]) -> u64 {
    let (mut m, mut i) = (0u64, 0);
    while i < regs.len() {
        m |= 1 << (32 + regs[i].number());
        i += 1;
    }
    m
}
