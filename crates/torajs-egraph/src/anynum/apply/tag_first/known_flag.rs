//! The flag a pair test's int arm is entered on is true there.
//!
//! After the tag-first rewrite the int arm is entered from the flag
//! test's true edge, and an int32 def into the cell whose flag that is
//! writes `true` into the flag again: one instruction per trip that
//! leaves the lane as it was. Such a write goes where every path from
//! the flag test to it leaves the flag unwritten, so the flag still
//! holds the int32 decision the box itself made. Run on the final graph:
//! a block an arm copy also cloned keeps its own predecessors.

use crate::id_hash::HashSet;

use torajs_core::ssa::{BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId};

use crate::float_demote::cfg::successors;

/// A block `test` that branches on `flag`, its true edge into the int arm.
struct Entered {
    test: BlockId,
    flag: ValueId,
}

/// For each flag test `(test, flag, int arm)` of `entered`, drops in what
/// the int arm reaches in the fast copy `in_fast` (stopping at `header`)
/// every write of `true` into the flag that holds it already.
pub(super) fn drop_known_writes(
    func: &mut Function,
    entered: &[(BlockId, Operand, BlockId)],
    in_fast: &HashSet<BlockId>,
    header: BlockId,
) {
    for &(test, flag, int_arm) in entered {
        let Operand::Value(flag) = flag else {
            continue;
        };
        let arm = super::reach(func, int_arm, in_fast, header);
        let e = Entered { test, flag };
        drop_in(func, &e, &arm);
    }
}

fn drop_in(func: &mut Function, e: &Entered, arm: &[BlockId]) {
    let in_arm: HashSet<BlockId> = arm.iter().copied().collect();
    // the predecessors of each block, `None` for the flag test's true edge
    let mut preds: Vec<Vec<Option<BlockId>>> = vec![Vec::new(); func.blocks.len()];
    for b in &func.blocks {
        for s in successors(&b.term).filter(|s| in_arm.contains(s)) {
            let on_true = b.id == e.test && true_edge_only(&b.term, s);
            preds[s.0 as usize].push((!on_true).then_some(b.id));
        }
    }
    // the flag is true at the end of the block, on every path in; a
    // greatest fixpoint from all true, so a cycle inside the arm that
    // never writes the flag keeps it
    let mut out: Vec<bool> = vec![true; func.blocks.len()];
    let entry = |out: &[bool], b: BlockId| {
        preds[b.0 as usize].iter().all(|p| match p {
            None => true,
            Some(p) => in_arm.contains(p) && out[p.0 as usize],
        })
    };
    loop {
        let mut changed = false;
        for &b in arm {
            let mut known = entry(&out, b);
            for inst in &func.blocks[b.0 as usize].insts {
                if inst.result == Some(e.flag) {
                    known = writes_true(inst);
                }
            }
            if out[b.0 as usize] && !known {
                out[b.0 as usize] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for &b in arm {
        let mut known = entry(&out, b);
        func.blocks[b.0 as usize].insts.retain(|inst| {
            if inst.result != Some(e.flag) {
                return true;
            }
            let keep = !(known && writes_true(inst));
            known = writes_true(inst);
            keep
        });
    }
}

/// Whether `term` reaches `b` only on the true edge of a branch.
fn true_edge_only(term: &Terminator, b: BlockId) -> bool {
    matches!(term, Terminator::CondBr { then_blk, else_blk, .. }
        if *then_blk == b && *else_blk != b)
}

fn writes_true(inst: &Inst) -> bool {
    matches!(
        inst.kind,
        InstKind::Copy(Type::Bool, Operand::ConstBool(true))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_core::ssa::{Block, ValueInfo};

    fn set(to: bool) -> Inst {
        Inst {
            result: Some(ValueId(0)),
            kind: InstKind::Copy(Type::Bool, Operand::ConstBool(to)),
            origin: None,
        }
    }

    /// bb0: cond_br %0, bb1, bb2 · bb1: %0 = true; br bb3
    /// bb2: %0 = false; br bb3 · bb3: %0 = true; br bb4 · bb4: %0 = true; ret
    #[test]
    fn a_write_is_dropped_only_where_every_path_in_holds_the_flag() {
        let terms = [
            Terminator::CondBr {
                cond: Operand::Value(ValueId(0)),
                then_blk: BlockId(1),
                else_blk: BlockId(2),
            },
            Terminator::Br(BlockId(3)),
            Terminator::Br(BlockId(3)),
            Terminator::Br(BlockId(4)),
            Terminator::Ret(None),
        ];
        let insts = [
            vec![],
            vec![set(true)],
            vec![set(false)],
            vec![set(true)],
            vec![set(true)],
        ];
        let mut func = Function {
            name: "f".into(),
            params: vec![],
            ret: Type::Void,
            blocks: (terms.into_iter().zip(insts).enumerate())
                .map(|(i, (term, insts))| Block {
                    id: BlockId(i as u32),
                    insts,
                    term,
                })
                .collect(),
            values: vec![ValueInfo {
                ty: Type::Bool,
                name: None,
            }],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        };
        let e = Entered {
            test: BlockId(0),
            flag: ValueId(0),
        };
        // bb2 is not in the arm: a path from it does not hold the flag
        drop_in(&mut func, &e, &[BlockId(1), BlockId(3), BlockId(4)]);
        let left: Vec<usize> = func.blocks.iter().map(|b| b.insts.len()).collect();
        assert_eq!(left, [0, 0, 1, 1, 0]);
    }
}
