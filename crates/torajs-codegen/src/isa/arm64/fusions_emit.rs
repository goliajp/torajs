//! The inst loop's question to the fusions of [`super::fusions`], as
//! code: an instruction of a fused group emits the group, one absorbed
//! into a neighbour emits nothing.

use torajs_core::ssa::{Block, Inst, InstKind, Operand};

use super::fusions::Fusions;
use super::{cmp, global_access_emit, store_pair};
use crate::reg::Reg;
use crate::regalloc::Assignment;
use crate::reloc::AsmReloc as Reloc;

impl Fusions {
    /// True when instruction `ii` of `block` was handled here (emitted
    /// as its fused group, or absorbed into one); false when the
    /// caller emits it on its own.
    pub(super) fn emit(
        &self,
        bytes: &mut Vec<u8>,
        relocs: &mut Vec<Reloc>,
        block: &Block,
        ii: usize,
        inst: &Inst,
        alloc: &Assignment,
    ) -> bool {
        let (b, i) = (block.id.0, ii as u32);
        if self.throw_probes.get(&b).is_some_and(|&first| ii >= first) {
            return true; // the terminator branches on x21 instead
        }
        if self.dead_refs.contains(&(b, i)) || self.globals.absorbed(b, i) {
            return true;
        }
        if self.low32.emit(bytes, (b, i), inst, alloc, self.jscvt) {
            return true;
        }
        if let Some(sym) = self.globals.paged_sym(b, i) {
            global_access_emit::emit_paged(bytes, relocs, inst, sym, alloc);
            return true;
        }
        if let Some(acc) = self.globals.access(b, i) {
            global_access_emit::emit(bytes, relocs, inst, acc, alloc);
            return true;
        }
        if let Some(fc) = self.cmps.get(&b) {
            let tail = block.insts.len() - 1;
            if ii == tail || (fc.bits.is_some() && ii + 1 == tail) {
                return true; // the CondBr emits this compare (and AND) fused
            }
        }
        if self.select_cmps.contains_key(&(b, i)) || self.select_incs.absorbed(b, i) {
            return true; // the next Select or a CSINC downstream emits it fused
        }
        if let Some(plan) = self.select_incs.plan(b, i) {
            cmp::emit_select_inc(bytes, inst, plan, alloc);
            return true;
        }
        if let Some(pair) = self.store_pairs.get(&(b, i)) {
            store_pair::emit(bytes, pair, alloc);
            return true;
        }
        if ii > 0 && self.store_pairs.contains_key(&(b, i - 1)) {
            return true; // the store before emitted this one as its pair
        }
        if let InstKind::Select(ty, _, then_op, else_op) = &inst.kind
            && ii > 0
            && let Some(fc) = self.select_cmps.get(&(b, i - 1))
        {
            cmp::emit_select_fused(bytes, inst, ty, fc, then_op, else_op, alloc);
            return true;
        }
        if let (InstKind::ZExtI32ToI64(Operand::Value(src)), Some(r)) = (&inst.kind, inst.result)
            && alloc.widened.contains(&r.0)
            && matches!(alloc.of(r), Reg::Gpr(_))
            && alloc.of(r) == alloc.of(*src)
        {
            return true; // the load's register already holds it widened
        }
        false
    }
}
