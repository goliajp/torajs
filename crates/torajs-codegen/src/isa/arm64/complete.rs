//! What compiles a function for this target: in its module, or on its
//! own.

use torajs_core::ssa::{FuncId, Function, Module};

use super::Arm64;
use crate::CompiledFunction;
use crate::compile::{ModuleFacts, WithLoops, compile_function, compile_function_at_with_loops};
use crate::isa::Complete;

impl Complete for Arm64 {
    fn module_facts(module: &Module) -> ModuleFacts {
        (ModuleFacts::of(module).with_in_slots::<Self>(module)).with_pops::<Self>(module)
    }

    fn compile_module_function(
        func: &Function,
        id: FuncId,
        facts: &ModuleFacts,
    ) -> Result<WithLoops, Self::Unsupported> {
        compile_function_at_with_loops::<Self>(func, id, facts)
    }
}

impl Arm64 {
    /// `func` compiled for this target on its own, outside any module:
    /// no cross-function signatures, so a call passes its arguments in
    /// the lanes of their own types.
    pub fn compile_function(func: &Function) -> CompiledFunction {
        compile_function::<Self>(func).map_symbols(|target| target.legacy_name().into_owned())
    }
}
