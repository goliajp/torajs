//! The instruction fusions of one function, planned once, and the
//! question the inst loop asks before emitting an instruction alone:
//! is it part of a fused group, and if so, does it emit that group or
//! is it absorbed into a neighbour? A constant address nothing reads
//! is answered here too: it emits nothing.

use torajs_core::ssa::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{Function, InstKind};

use super::ModuleFacts;
use super::brfuse::{self, FusedCmp, FusedSelCmp};
use super::global_access::{self, GlobalAccesses};
use super::low32::Low32;
use super::throw_probe;
use super::throw_reg::Role;
use crate::isa::arm64::selinc::{self, SelectIncs};
use crate::isa::arm64::store_pair::{self, StorePair};
use crate::regalloc::Assignment;

pub(crate) struct Fusions {
    /// Block-tail single-use ICmp + CondBr pairs fuse into cmp+b.cond
    /// (or cbz/cbnz) — the inst loop skips the compare, the terminator
    /// emits it. See compile/brfuse.rs.
    pub(crate) cmps: HashMap<u32, FusedCmp>,
    pub(crate) select_cmps: HashMap<(u32, u32), FusedSelCmp>,
    /// `select c, (x+1), x` collapses into one CSINC, absorbing the ADD
    /// (and the ICmp behind it, which the ADD used to keep out of
    /// fusible_select_cmps' adjacency window). See compile/selinc.rs.
    pub(crate) select_incs: SelectIncs,
    /// Adjacent stores into neighbouring words, keyed by the first;
    /// the second is absorbed. See compile/store_pair.rs.
    pub(crate) store_pairs: HashMap<(u32, u32), StorePair>,
    /// `global_ref` / string / fn address materializations whose value
    /// no instruction or terminator reads (an inlined constructor's
    /// unused `new.target` name): an ADRP + ADD each, for nothing.
    pub(crate) dead_refs: HashSet<(u32, u32)>,
    /// 8-byte loads and stores through a symbol address nothing else
    /// reads, which fold the address's low half. See
    /// compile/global_access.rs.
    pub(crate) globals: GlobalAccesses,
    /// Blocks whose tail probe of the pending-throw flag reads x21
    /// instead, by the index of the first instruction it absorbs. See
    /// compile/throw_reg.rs.
    pub(crate) throw_probes: HashMap<u32, usize>,
    /// int32s whose upper half nothing reads, and the `shl 32; ashr 32`
    /// pairs that shrink. See compile/low32.rs.
    pub(crate) low32: Low32,
    /// The target has FEAT_JSCVT (`ModuleFacts::jscvt`).
    pub(crate) jscvt: bool,
}

impl Fusions {
    pub(crate) fn of(
        func: &Function,
        alloc: &Assignment,
        facts: &ModuleFacts,
        role: Role,
        bit_tests: bool,
    ) -> Self {
        let uses = brfuse::count_uses(func);
        let throw_probes = if role.reads {
            throw_probe::probes(func, &facts.throw_reg, &uses)
        } else {
            HashMap::default()
        };
        let cmps = brfuse::fusible_cmps(func, &uses, bit_tests);
        let low32 = Low32::plan(func, &uses, &cmps);
        Fusions {
            cmps,
            select_cmps: brfuse::fusible_select_cmps(func, &uses, alloc),
            select_incs: selinc::fusible_select_incs(func, &uses),
            store_pairs: store_pair::plan(func, alloc),
            dead_refs: dead_refs(func, &uses),
            globals: global_access::plan(func, &uses, &facts.aligned8),
            throw_probes,
            low32,
            jscvt: facts.jscvt,
        }
    }

    /// Whether the terminator of `block` branches on x21.
    pub(crate) fn reads_throw_reg(&self, block: u32) -> bool {
        self.throw_probes.contains_key(&block)
    }

    /// The compare the terminator of `block` emits fused.
    pub(crate) fn cmp_of(&self, block: u32) -> Option<&FusedCmp> {
        self.cmps.get(&block)
    }
}

fn dead_refs(func: &Function, uses: &super::brfuse::Uses) -> HashSet<(u32, u32)> {
    let mut out = HashSet::default();
    for block in &func.blocks {
        for (ii, inst) in block.insts.iter().enumerate() {
            let is_ref = matches!(
                inst.kind,
                InstKind::GlobalRef(_)
                    | InstKind::StringRef(_)
                    | InstKind::StaticStrRef(_)
                    | InstKind::FnAddr(_)
                    | InstKind::BoxedEntryAddr(_)
            );
            if is_ref && inst.result.is_some_and(|r| !uses.contains_key(&r)) {
                out.insert((block.id.0, ii as u32));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::compile_function;
    use crate::isa::Arm64;
    use torajs_core::ssa::{Function, GlobalTarget, InstKind, Operand, Terminator, Type};

    /// ADRP, any register and page.
    fn is_adrp(w: u32) -> bool {
        w & 0x9F00_0000 == 0x9000_0000
    }

    fn with_ref(read: bool) -> Function {
        let mut f = Function::new("t", Type::I64);
        let b = f.add_block();
        let g = f.append_inst(
            b,
            InstKind::GlobalRef(GlobalTarget::Data(torajs_core::ssa::DataId(0))),
            Type::Ptr,
            None,
        );
        let ret = if read {
            Operand::Value(f.append_inst(
                b,
                InstKind::Load(Type::I64, Operand::Value(g), 0),
                Type::I64,
                None,
            ))
        } else {
            Operand::ConstI64(0)
        };
        f.set_term(b, Terminator::Ret(Some(ret)));
        f
    }

    #[test]
    fn an_address_nothing_reads_emits_nothing() {
        let words = |f: &Function| -> Vec<u32> {
            compile_function::<Arm64>(f)
                .bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| u32::from_le_bytes(*c))
                .collect()
        };
        assert!(!words(&with_ref(false)).into_iter().any(is_adrp));
        assert!(words(&with_ref(true)).into_iter().any(is_adrp));
    }
}
