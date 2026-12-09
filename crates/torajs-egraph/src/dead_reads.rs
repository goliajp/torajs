//! Reads whose value nothing reads.
//!
//! Codegen emits every definition it is handed, so a load, an address
//! or a pointer cast that no instruction and no terminator reads still
//! costs its instruction wherever it sits. The array-header re-read
//! after a kernel call refreshes every word it caches, also one the
//! rest of the loop never reads again (`str-concat-ascii-escape-*`
//! re-reads the ring's length after each slow-path store, and nothing
//! reads it), and passes that rewrite a read's last reader leave the
//! read behind. A read has no effect of its own: dropping one that
//! nothing reads changes no value the program computes. That holds
//! while the IR has no volatile or atomic load and the runtime turns
//! no memory fault into a JS exception. Runs after
//! every pass that rewrites instructions. `TORAJS_DEAD_READS_OFF=1`
//! skips, `TORAJS_DEAD_READS_STATS=1` counts.

use torajs_core::ssa::{InstKind, Module};

use crate::branch_fold::{is_removable, sweep_dead};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DeadReadStats {
    /// Instructions removed, the reads and the values only they fed.
    pub removed: u32,
}

pub fn drop_dead_reads(module: &mut Module) -> DeadReadStats {
    let mut stats = DeadReadStats::default();
    for func in module.funcs.iter_mut().filter(|f| !f.is_declaration()) {
        stats.removed += sweep_dead(func, |k| is_removable(k) || is_read(k));
    }
    stats
}

/// A read of memory, a symbol's address, or a pointer cast.
fn is_read(kind: &InstKind) -> bool {
    matches!(
        kind,
        InstKind::Load(..)
            | InstKind::LoadDyn(..)
            | InstKind::LoadDynScaled8(..)
            | InstKind::LoadU8Dyn(..)
            | InstKind::LoadU16Dyn(..)
            | InstKind::StaticStrRef(_)
            | InstKind::GlobalRef(_)
            | InstKind::FnAddr(_)
            | InstKind::BoxedEntryAddr(_)
            | InstKind::IntToPtr(_)
            | InstKind::PtrToInt(_)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_core::ssa::{
        Block, BlockId, Function, Inst, Operand, Terminator, Type, ValueId, ValueInfo,
    };

    fn inst(result: Option<u32>, kind: InstKind) -> Inst {
        Inst {
            result: result.map(ValueId),
            kind,
            origin: None,
        }
    }

    fn v(id: u32) -> Operand {
        Operand::Value(ValueId(id))
    }

    /// `%0` an array param; a length read handed to a cell nothing
    /// reads, a data-pointer read the return reads.
    fn module() -> Module {
        let f = Function {
            name: "f".into(),
            params: vec![ValueId(0)],
            ret: Type::Ptr,
            values: vec![
                ValueInfo {
                    ty: Type::I64,
                    name: None
                };
                4
            ],
            blocks: vec![Block {
                id: BlockId(0),
                insts: vec![
                    inst(Some(1), InstKind::Load(Type::I64, v(0), 8)),
                    inst(Some(2), InstKind::Copy(Type::I64, v(1))),
                    inst(Some(3), InstKind::Load(Type::Ptr, v(0), 32)),
                    inst(None, InstKind::Store(v(3), v(0), 32)),
                ],
                term: Terminator::Ret(Some(v(3))),
            }],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        };
        Module {
            funcs: vec![f],
            ..Default::default()
        }
    }

    #[test]
    fn a_read_only_a_dead_cell_takes_goes_with_it() {
        let mut m = module();
        assert_eq!(drop_dead_reads(&mut m), DeadReadStats { removed: 2 });
        let kinds: Vec<&InstKind> = m.funcs[0].blocks[0].insts.iter().map(|i| &i.kind).collect();
        assert!(matches!(
            kinds[..],
            [InstKind::Load(Type::Ptr, ..), InstKind::Store(..)]
        ));
    }

    #[test]
    fn a_read_something_reads_stays() {
        let mut m = module();
        m.funcs[0].blocks[0].term = Terminator::Ret(Some(v(2)));
        assert_eq!(drop_dead_reads(&mut m), DeadReadStats { removed: 0 });
        assert_eq!(m.funcs[0].blocks[0].insts.len(), 4);
    }
}
