//! The control-flow questions `reread` asks: where the loop's
//! preheader is (making one when the loop has several ways in), and
//! which header-word reads may hand their uses the register cell
//! itself rather than a copy of it.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{BinOp, Block, BlockId, Function, InstKind, Operand, Terminator, ValueId};

use super::super::{ARR_CAP_HEAD_OFF, ARR_DATA_PTR_OFF, ARR_LEN_OFF};
use super::plan::ARR_WORD_OFF;

use super::LoadRereadStats;

/// The loop's preheader: its single way in from outside when that is a
/// plain jump, otherwise a new block every outside edge now goes
/// through.
pub(super) fn preheader(
    func: &mut Function,
    header: BlockId,
    body: &HashSet<BlockId>,
    stats: &mut LoadRereadStats,
) -> BlockId {
    let outside: Vec<BlockId> = (0..func.blocks.len() as u32)
        .map(BlockId)
        .filter(|b| !body.contains(b) && jumps_to(&func.blocks[b.0 as usize].term, header))
        .collect();
    if let [p] = outside.as_slice()
        && matches!(func.blocks[p.0 as usize].term, Terminator::Br(_))
    {
        return *p;
    }
    let pre = BlockId(func.blocks.len() as u32);
    func.blocks.push(Block {
        id: pre,
        insts: Vec::new(),
        term: Terminator::Br(header),
    });
    for b in outside {
        match &mut func.blocks[b.0 as usize].term {
            Terminator::Br(t) => *t = pre,
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => {
                for t in [then_blk, else_blk] {
                    if *t == header {
                        *t = pre;
                    }
                }
            }
            Terminator::Ret(_) | Terminator::Unreachable => {}
        }
    }
    stats.preheaders_made += 1;
    pre
}

pub(super) fn succs(term: &Terminator) -> impl Iterator<Item = BlockId> {
    let (a, b) = match term {
        Terminator::Br(t) => (Some(*t), None),
        Terminator::CondBr {
            then_blk, else_blk, ..
        } => (Some(*then_blk), Some(*else_blk)),
        Terminator::Ret(_) | Terminator::Unreachable => (None, None),
    };
    a.into_iter().chain(b)
}

/// Whether `term` may jump to `to`.
pub(super) fn jumps_to(term: &Terminator, to: BlockId) -> bool {
    succs(term).any(|s| s == to)
}

/// Blocks of `within` reachable from `from`'s successors without
/// passing through `header` (the next iteration starts there).
fn reach(
    func: &Function,
    from: &[BlockId],
    header: BlockId,
    within: impl Fn(BlockId) -> bool,
) -> HashSet<BlockId> {
    let mut seen: HashSet<BlockId> = HashSet::default();
    let mut work: Vec<BlockId> = from
        .iter()
        .flat_map(|b| succs(&func.blocks[b.0 as usize].term))
        .collect();
    while let Some(b) = work.pop() {
        if b == header || !within(b) || !seen.insert(b) {
            continue;
        }
        work.extend(succs(&func.blocks[b.0 as usize].term));
    }
    seen
}

/// The blocks that use each value that can be a header-word read (a
/// load at a word offset, or a mask of one), found in one walk before
/// the function's first loop is rewritten. A rewrite changes only the
/// uses of its own array's reads in that loop, and the blocks it adds
/// use no read of any other loop, so the lists stay right for every
/// loop taken after it.
pub(super) struct ReadUses {
    /// per value, its list in `used` (`u32::MAX`: not a read)
    slot: Vec<u32>,
    used: Vec<Vec<BlockId>>,
}

impl ReadUses {
    pub(super) fn new(func: &Function) -> Self {
        let mut slot = vec![u32::MAX; func.values.len()];
        let mut n = 0u32;
        for inst in func.blocks.iter().flat_map(|b| &b.insts) {
            let read = matches!(
                inst.kind,
                InstKind::Load(
                    _,
                    Operand::Value(_),
                    ARR_WORD_OFF | ARR_LEN_OFF | ARR_CAP_HEAD_OFF | ARR_DATA_PTR_OFF
                ) | InstKind::BinOp(BinOp::And, Operand::Value(_), Operand::ConstI64(_))
            );
            if let (true, Some(r)) = (read, inst.result) {
                slot[r.0 as usize] = n;
                n += 1;
            }
        }
        let mut used: Vec<Vec<BlockId>> = vec![Vec::new(); n as usize];
        for (bi, block) in func.blocks.iter().enumerate() {
            let b = BlockId(bi as u32);
            let mut note = |v: ValueId| {
                if let Some(us) = used.get_mut(slot[v.0 as usize] as usize) {
                    us.push(b);
                }
            };
            for inst in &block.insts {
                torajs_core::ssa::visit_value_operands(&inst.kind, &mut note);
            }
            if let Terminator::CondBr {
                cond: Operand::Value(v),
                ..
            }
            | Terminator::Ret(Some(Operand::Value(v))) = &block.term
            {
                note(*v);
            }
        }
        ReadUses { slot, used }
    }

    /// The blocks that use read `r`, once per use; `None` for a value
    /// made after the walk, which keeps its copy of the cell.
    pub(super) fn of(&self, r: ValueId) -> Option<&[BlockId]> {
        let k = *self.slot.get(r.0 as usize)?;
        self.used.get(k as usize).map(Vec::as_slice)
    }
}

/// Of the header-word reads `reads` (result, block, index) in the
/// loop made of `body`, those whose every use sees the cell holding the
/// value the read would have produced: no re-read (`rereads`: block →
/// indexes of the kernel calls followed by one) lies after the read in
/// its block, or on a path from it to a use within the same iteration.
/// Their uses can name the cell directly; the others keep
/// `r = copy cell`.
///
/// Only the header enters the loop, so a path from the read stays in
/// the body until it leaves for good: the walks run inside the body,
/// and the blocks past an exit are walked, once per exit target, only
/// for a read used out there.
pub(super) fn direct_reads(
    func: &Function,
    header: BlockId,
    body: &HashSet<BlockId>,
    reads: &[(ValueId, BlockId, usize)],
    rereads: &HashMap<BlockId, Vec<usize>>,
    uses: &ReadUses,
) -> HashSet<ValueId> {
    let inside = |b: BlockId| body.contains(&b);
    let kernel_blocks: Vec<BlockId> = rereads.keys().copied().collect();
    // per exit target: it and the blocks past it
    let mut past: HashMap<BlockId, HashSet<BlockId>> = HashMap::default();
    // per read block: the blocks a re-read after it may reach this trip
    let mut tainted_from: HashMap<BlockId, HashSet<BlockId>> = HashMap::default();
    let mut direct = HashSet::default();
    for (r, d, i) in reads {
        if rereads.get(d).is_some_and(|ks| ks.iter().any(|k| k > i)) {
            continue;
        }
        let Some(us) = uses.of(*r) else {
            continue;
        };
        if us.is_empty() {
            direct.insert(*r);
            continue;
        }
        let tainted = tainted_from.entry(*d).or_insert_with(|| {
            let after_def = reach(func, &[*d], header, inside);
            let hit: Vec<BlockId> = kernel_blocks
                .iter()
                .copied()
                .filter(|k| after_def.contains(k))
                .collect();
            let mut tainted = reach(func, &hit, header, inside);
            tainted.extend(hit);
            tainted
        });
        let mut seen_outside = |u: BlockId| {
            let exits: Vec<BlockId> = (tainted.iter())
                .flat_map(|b| succs(&func.blocks[b.0 as usize].term))
                .filter(|&s| s != header && !inside(s))
                .collect();
            exits.into_iter().any(|s| {
                past.entry(s)
                    .or_insert_with(|| {
                        let mut set = reach(func, &[s], header, |_| true);
                        set.insert(s);
                        set
                    })
                    .contains(&u)
            })
        };
        let clean = us.iter().all(|&u| {
            u == *d
                || match inside(u) {
                    true => !tainted.contains(&u),
                    false => !seen_outside(u),
                }
        });
        if clean {
            direct.insert(*r);
        }
    }
    direct
}
