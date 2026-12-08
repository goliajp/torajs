//! Call builders shared by the tests of this crate.

use torajs_core::ssa::{CallTarget, FuncId, IndirectTag, InstKind, Operand, SigId};

pub(crate) fn call_to(fid: FuncId, args: Vec<Operand>) -> InstKind {
    InstKind::Call(CallTarget::post_settle(fid), args)
}

pub(crate) fn call_through(sig: SigId, ptr: Operand, args: Vec<Operand>) -> InstKind {
    InstKind::CallIndirect(IndirectTag::post_settle(), sig, ptr, args)
}
