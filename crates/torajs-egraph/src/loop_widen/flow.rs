//! Control-flow questions the widening pass asks of the scalar loop.

use torajs_core::ssa::{BlockId, Function, Operand, Terminator, ValueId, visit_value_operands};

pub(super) fn successors(term: &Terminator) -> impl Iterator<Item = BlockId> + '_ {
    let out = match term {
        Terminator::Br(b) => [Some(*b), None],
        Terminator::CondBr {
            then_blk, else_blk, ..
        } => [Some(*then_blk), Some(*else_blk)],
        Terminator::Ret(_) | Terminator::Unreachable => [None, None],
    };
    out.into_iter().flatten()
}

/// Is one of `vals` read on some path from the top of `from` before a
/// def of it? `vals` must be sorted and free of repeats.
///
/// One walk answers for up to 64 values at once: a block is entered
/// with the mask of values that reach its top undefined on some path,
/// and entered again only with bits not already carried in, so each
/// block is scanned once per distinct arrival rather than once per
/// value.
pub(super) fn any_live_in(func: &Function, from: BlockId, vals: &[ValueId]) -> bool {
    debug_assert!(vals.windows(2).all(|w| w[0].0 < w[1].0));
    vals.chunks(64)
        .any(|group| any_live_in_group(func, from, group))
}

fn any_live_in_group(func: &Function, from: BlockId, group: &[ValueId]) -> bool {
    let bit = |x: ValueId| match group.binary_search_by_key(&x.0, |y| y.0) {
        Ok(i) => 1u64 << i,
        Err(_) => 0,
    };
    let mut seen = vec![0u64; func.blocks.len()];
    let mut work = vec![(from, u64::MAX >> (64 - group.len()))];
    while let Some((b, mask)) = work.pop() {
        let mut alive = mask & !seen[b.0 as usize];
        if alive == 0 {
            continue;
        }
        seen[b.0 as usize] |= alive;
        let block = &func.blocks[b.0 as usize];
        for inst in &block.insts {
            let mut used = 0;
            visit_value_operands(&inst.kind, |x| used |= bit(x));
            if used & alive != 0 {
                return true;
            }
            if let Some(r) = inst.result {
                alive &= !bit(r);
                if alive == 0 {
                    break;
                }
            }
        }
        if alive == 0 {
            continue;
        }
        let term_reads = match &block.term {
            Terminator::CondBr {
                cond: Operand::Value(c),
                ..
            }
            | Terminator::Ret(Some(Operand::Value(c))) => bit(*c) & alive != 0,
            _ => false,
        };
        if term_reads {
            return true;
        }
        for s in successors(&block.term) {
            work.push((s, alive));
        }
    }
    false
}
