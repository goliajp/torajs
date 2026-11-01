//! A convention whose argument and return registers include reserved
//! operand scratch, as rdx / rcx / rax do under System V x86-64: no
//! value may stay in one across an instruction. It drives the
//! target-neutral allocator and shrink-wrap planner only; it emits no
//! code.

use torajs_core::ssa::{FuncId, Function, TargetFacts};

use super::{Arm64, Isa};
use crate::CompiledFunction;
use crate::compile::pin_reg::PinRole;
use crate::compile::throw_reg::Role;
use crate::compile::{EmittedBody, ModuleFacts};
use crate::frame::FrameLayout;
use crate::reg::{Fpr, Gpr};
use crate::regalloc::Assignment;

/// AArch64's pools with `x10` / `x9` as the second and third integer
/// argument registers, `v17` as the second floating-point one, and
/// `x11` / `v16` as the return registers, all reserved scratch.
#[derive(Copy, Clone, Default, Debug)]
pub(crate) struct TestIsa;

impl Isa for TestIsa {
    const ARG: &'static [Gpr] = &[
        Gpr::X0,
        Gpr::X10,
        Gpr::X9,
        Gpr::X3,
        Gpr::X4,
        Gpr::X5,
        Gpr::X6,
        Gpr::X7,
    ];
    const RET: Gpr = Gpr::X11;
    const RESERVED_OP_SCRATCH: &'static [Gpr] = Arm64::RESERVED_OP_SCRATCH;
    const CALLER_SAVED_SCRATCH: &'static [Gpr] = Arm64::CALLER_SAVED_SCRATCH;
    const CALLEE_SAVED_SCRATCH: &'static [Gpr] = Arm64::CALLEE_SAVED_SCRATCH;
    const FP_ARG: &'static [Fpr] = &[
        Fpr::V0,
        Fpr::V17,
        Fpr::V2,
        Fpr::V3,
        Fpr::V4,
        Fpr::V5,
        Fpr::V6,
        Fpr::V7,
    ];
    const FP_RET: Fpr = Fpr::V16;
    const FP_RESERVED_OP_SCRATCH: &'static [Fpr] = Arm64::FP_RESERVED_OP_SCRATCH;
    const FP_CALLER_SAVED_SCRATCH: &'static [Fpr] = Arm64::FP_CALLER_SAVED_SCRATCH;
    const FP_CALLEE_SAVED_SCRATCH: &'static [Fpr] = Arm64::FP_CALLEE_SAVED_SCRATCH;
    const THROW_REG: Gpr = Arm64::THROW_REG;
    const PIN_LEN: Gpr = Arm64::PIN_LEN;
    const PIN_DATA: Gpr = Arm64::PIN_DATA;
    const PIN_SCALARS: &'static [Gpr] = Arm64::PIN_SCALARS;
    const FACTS: TargetFacts = Arm64::FACTS;

    fn emit_function(
        _: &Function,
        _: &Assignment,
        _: &ModuleFacts,
        _: &FrameLayout,
        _: (Role, PinRole),
    ) -> EmittedBody {
        unreachable!("allocator-only test target")
    }

    fn compile_module_function(
        _: &Function,
        _: FuncId,
        _: &ModuleFacts,
    ) -> (CompiledFunction, Vec<(u32, u32)>) {
        unreachable!("allocator-only test target")
    }

    fn compile_function(_: &Function) -> CompiledFunction {
        unreachable!("allocator-only test target")
    }
}
