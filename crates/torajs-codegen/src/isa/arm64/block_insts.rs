//! The instructions of one block ahead of its sibling call or
//! terminator, each one fused, folded into a select, or emitted alone.

use torajs_core::ssa::{Block, Function};

use super::cold_tail::ColdTail;
use super::inst::emit_inst_at;
use super::{ModuleFacts, cond_flags, fusions, throw_reg_emit};
use crate::regalloc::Assignment;
use crate::reloc::AsmReloc as Reloc;

/// The instructions of `block` ahead of `end` (a sibling call, or the
/// terminator); `slot` numbers the first as liveness does.
#[allow(clippy::too_many_arguments)] // the block loop's state, passed through
pub(super) fn emit_block_insts(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    func: &Function,
    (block, end, slot): (&Block, usize, u32),
    alloc: &Assignment,
    facts: &ModuleFacts,
    fusions: &fusions::Fusions,
    throws: &throw_reg_emit::BlockHooks,
    tail: &mut ColdTail,
) {
    let mut flags = cond_flags::CondFlags::default();
    // never across a block start: another way in may not have run
    // the call before
    let mut carry = None;
    for (ii, inst) in block.insts[..end].iter().enumerate() {
        if !(fusions.emit(bytes, relocs, block, ii, inst, alloc)
            || flags.emit_select(bytes, inst, alloc))
        {
            let site = slot + ii as u32;
            let at = (site, &mut carry);
            emit_inst_at(bytes, relocs, func, inst, alloc, facts, at, tail);
        }
        throws.after_inst(bytes, block, ii);
    }
}
