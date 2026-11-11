//! x86-64 under the Microsoft x64 calling convention ("x64 calling
//! convention" and "x64 ABI conventions", Microsoft Learn), which the
//! same emitters as System V emit for: the first four arguments by
//! position in rcx, rdx, r8, r9 or xmm0-xmm3, the rest in 8-byte stack
//! slots above a 32-byte home area the caller reserves at every call;
//! rbx, rbp, rdi, rsi, r12-r15 and all 128 bits of xmm6-xmm15
//! preserved.

use torajs_core::ssa::{FuncId, Function, Module, TargetFacts};

use super::{Unsupported, X86_64, body};
use crate::compile::pin_reg::PinRole;
use crate::compile::throw_reg::Role;
use crate::compile::{EmittedBody, ModuleFacts, WithLoops, compile_function_at_with_loops};
use crate::frame::FrameLayout;
use crate::isa::{Complete, Isa};
use crate::reg::{Fpr, Gpr};
use crate::regalloc::Assignment;

#[derive(Copy, Clone, Default, Debug)]
pub struct X86_64Win64;

// The integer scratch is System V's, which the emitters name directly:
// rax, rcx, rdx are the fixed operands of division, the wide multiply
// and a variable shift, and r11 is volatile here too. rcx and rdx are
// also the first two argument registers, which the allocator moves out
// of, as it does rdx and rcx under System V. On the floating-point side
// the left operand and the staging register stay off the argument
// registers, which a call's argument setup writes while it still uses
// them; the right operand, which it never uses, is xmm3. No pool holds
// a return register, the throw and pin registers come out of the
// callee-saved pool, and the argument registers outside the reserved
// ones are caller-saved pool registers.
const _: () = {
    use super::super::{fpr_mask, gpr_mask};
    type W = X86_64Win64;
    let reserved = gpr_mask(W::RESERVED_OP_SCRATCH);
    assert!(reserved == gpr_mask(X86_64::RESERVED_OP_SCRATCH));
    let mut i = 0;
    while i < 4 {
        assert!(W::RESERVED_OP_SCRATCH[i].number() == X86_64::RESERVED_OP_SCRATCH[i].number());
        i += 1;
    }
    let (caller, callee) = (
        gpr_mask(W::CALLER_SAVED_SCRATCH),
        gpr_mask(W::CALLEE_SAVED_SCRATCH),
    );
    assert!(reserved & caller == 0 && reserved & callee == 0 && caller & callee == 0);
    assert!(gpr_mask(W::ARG) & callee == 0);
    assert!(gpr_mask(W::ARG) & !(reserved | caller) == 0);
    let fp_reserved = fpr_mask(W::FP_RESERVED_OP_SCRATCH);
    let (fp_caller, fp_callee) = (
        fpr_mask(W::FP_CALLER_SAVED_SCRATCH),
        fpr_mask(W::FP_CALLEE_SAVED_SCRATCH),
    );
    assert!(fp_reserved & fp_caller == 0 && fp_reserved & fp_callee == 0);
    assert!(fp_caller & fp_callee == 0);
    let fp_arg = fpr_mask(W::FP_ARG);
    assert!(fp_arg & fp_callee == 0);
    assert!(fp_arg & fpr_mask(&[W::FP_RESERVED_OP_SCRATCH[0], W::FP_RESERVED_OP_SCRATCH[2]]) == 0);
    let fp_ret = fpr_mask(&[W::FP_RET]);
    assert!(fp_ret & (fp_reserved | fp_caller | fp_callee) == 0);
    let roles = gpr_mask(&[W::THROW_REG, W::PIN_LEN, W::PIN_DATA]);
    assert!(roles & callee == roles);
    assert!(gpr_mask(&[W::RET]) & (caller | callee) == 0);
    assert!(W::SHADOW_BYTES.is_multiple_of(16));
    // by position, the n-th argument takes the n-th register of its class
    assert!(!W::ARG_BY_POSITION || W::ARG.len() == W::FP_ARG.len());
};

impl Isa for X86_64Win64 {
    const ARG: &'static [Gpr] = &[Gpr::RCX, Gpr::RDX, Gpr::R8, Gpr::R9];

    const RET: Gpr = Gpr::RAX;

    const RESERVED_OP_SCRATCH: &'static [Gpr] = X86_64::RESERVED_OP_SCRATCH;

    /// r10, then the argument registers that are not reserved scratch;
    /// rsi and rdi are callee-saved here.
    const CALLER_SAVED_SCRATCH: &'static [Gpr] = &[Gpr::R10, Gpr::R9, Gpr::R8];

    /// rsi and rdi first: neither needs a REX prefix in a 32-bit form,
    /// nor a SIB byte or a displacement as a base, as r12 and r13 do.
    /// Then System V's order, which keeps the pin (r14, rbx) and throw
    /// (r12) registers last.
    const CALLEE_SAVED_SCRATCH: &'static [Gpr] = &[
        Gpr::RSI,
        Gpr::RDI,
        Gpr::R15,
        Gpr::R13,
        Gpr::R14,
        Gpr::RBX,
        Gpr::R12,
    ];

    const FP_ARG: &'static [Fpr] = &[Fpr::XMM0, Fpr::XMM1, Fpr::XMM2, Fpr::XMM3];

    const FP_RET: Fpr = Fpr::XMM0;

    const ARG_BY_POSITION: bool = true;
    const SHADOW_BYTES: u32 = 32;
    const STACK_PROBE: bool = true;

    /// xmm4 and xmm5, the volatile registers that pass no argument, as
    /// the left operand and the staging register, and xmm3 as the right
    /// operand: a double arriving fourth moves out on entry, where a
    /// callee-saved scratch register would cost every function using
    /// it a save and a restore.
    const FP_RESERVED_OP_SCRATCH: &'static [Fpr] = &[Fpr::XMM4, Fpr::XMM3, Fpr::XMM5];

    /// The argument registers but xmm0, the return register, and xmm3,
    /// reserved.
    const FP_CALLER_SAVED_SCRATCH: &'static [Fpr] = &[Fpr::XMM2, Fpr::XMM1];

    /// xmm6 and xmm7 first, which need no REX prefix.
    const FP_CALLEE_SAVED_SCRATCH: &'static [Fpr] = &[
        Fpr::XMM6,
        Fpr::XMM7,
        Fpr::XMM8,
        Fpr::XMM9,
        Fpr::XMM10,
        Fpr::XMM11,
        Fpr::XMM12,
        Fpr::XMM13,
        Fpr::XMM14,
        Fpr::XMM15,
    ];

    /// The whole register: a caller may keep more than a double there.
    const FP_SAVE_BYTES: u32 = 16;

    const THROW_REG: Gpr = X86_64::THROW_REG;
    const PIN_LEN: Gpr = X86_64::PIN_LEN;
    const PIN_DATA: Gpr = X86_64::PIN_DATA;
    const PIN_SCALARS: &'static [Gpr] = X86_64::PIN_SCALARS;

    const FACTS: TargetFacts = X86_64::FACTS;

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

impl Complete for X86_64Win64 {
    /// As System V: no throw register, pin or inline-intrinsic plan.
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
