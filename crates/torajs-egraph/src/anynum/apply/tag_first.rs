//! The int32 pair test of a sum, element tag first.
//!
//! `total + x` with both addends `any` branches to its int arm on
//! `is_int32 total & is_int32 x`; in the fast copy the first test is
//! the sum's flag lane. A loop whose addend may be a double runs the
//! double arm on most trips, and there the flag is read, and-ed and
//! branched on although the addend's own tag already decides the arm.
//!
//! So the branch tests the addend's tag first: a tag that is no int32
//! goes straight to a copy of the double arm in which that tag reads
//! `false` (its decode is the double one, with no flag left to test),
//! and only an int32 tag goes on to test the flag. The arms compute
//! what they did; only the order of two pure tests and the path to the
//! same arm change, so the box every def writes is the one it wrote.
//!
//! The double arm copied is what its entry reaches in the fast copy
//! without the loop header and without a block the int arm reaches: the
//! blocks only that arm runs. A value the arm defines and a block past
//! it reads would need a join of the two copies, so such an arm is left
//! as it was. `TORAJS_ANYNUM_TAG_FIRST_OFF=1` skips the rewrite.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{
    BinOp, Block, BlockId, FuncId, Function, InstKind, Operand, Terminator, ValueId,
};

use super::{Install, gain};

use crate::float_demote::cfg::{
    multi_def_values, remap_term_operand, retarget, successors, term_operand_value,
};
use crate::float_demote::push_value;
use crate::rc_peephole::visit_value_operands;
use crate::slot_forward::rewrite_operands;

/// A pair test: block `at` ends in a branch on `and` (instruction `k`)
/// of the flag and the tag.
struct PairTest {
    at: BlockId,
    k: usize,
    flag: Operand,
    tag: ValueId,
    /// the addend whose tag `tag` tests
    addend: Operand,
    int_arm: BlockId,
    dbl_arm: BlockId,
}

/// The rewrite on the fast copy `ins` installed, when a sum there may
/// turn double. Answers how many pair tests it rewrote.
pub(super) fn after_install(
    func: &mut Function,
    ins: &Install<'_>,
    length_get: Option<FuncId>,
) -> u32 {
    let fast: Vec<BlockId> = ins.plan.fast.iter().map(|b| ins.copy.blocks[b]).collect();
    if !gain::may_turn_double(func, &fast, length_get) {
        return 0;
    }
    let flags: HashSet<ValueId> = ins.lanes.values().map(|l| l.b).collect();
    let header = ins.copy.blocks[&ins.plan.header];
    tag_first(func, &fast, header, &flags, ins.outside)
}

/// Rewrites every pair test of the fast copy `fast` (headed by
/// `header`), whose flag lanes are `flags`. Blocks from `made` on are
/// the ones the install made. Answers how many it rewrote.
fn tag_first(
    func: &mut Function,
    fast: &[BlockId],
    header: BlockId,
    flags: &HashSet<ValueId>,
    made: usize,
) -> u32 {
    if crate::pass_gates::gate_off("ANYNUM_TAG_FIRST") {
        return 0;
    }
    let tests: Vec<PairTest> = fast
        .iter()
        .filter_map(|&b| pair_test(func, b, flags))
        .collect();
    if tests.is_empty() {
        return 0;
    }
    let in_fast: HashSet<BlockId> = fast.iter().copied().collect();
    let cells = multi_def_values(func);
    let mut done = 0;
    let mut moves: Vec<(Vec<u32>, u32)> = Vec::new();
    for t in tests {
        // the int arm moves with the flag test: only a block the install
        // made may be moved
        if !in_fast.contains(&t.int_arm) || read_elsewhere(func, &t, made) {
            continue;
        }
        let arm = only_from(func, &t, &in_fast, header);
        if arm.first() != Some(&t.dbl_arm) {
            continue;
        }
        let base = func.blocks.len() as u32;
        let Some(copy) = copy_arm(func, &arm, &cells, t.tag, made) else {
            continue;
        };
        if entered_only_from(func, &arm, t.at) {
            known_int(func, &arm, &t, &cells);
        }
        let test_flag = func.add_block();
        func.blocks[test_flag.0 as usize].term = Terminator::CondBr {
            cond: t.flag,
            then_blk: t.int_arm,
            else_blk: t.dbl_arm,
        };
        let block = &mut func.blocks[t.at.0 as usize];
        block.insts.remove(t.k);
        block.term = Terminator::CondBr {
            cond: Operand::Value(t.tag),
            then_blk: test_flag,
            else_blk: copy,
        };
        let mut moved: Vec<u32> = (base..test_flag.0).collect();
        moved.extend([test_flag.0, t.int_arm.0]);
        moves.push((moved, t.dbl_arm.0));
        done += 1;
    }
    if done > 0 {
        place(func, &moves);
    }
    done
}

/// Whether every way into `arm` but its first block's edge from
/// `from` comes from inside it. The copy appended after it is no way in.
fn entered_only_from(func: &Function, arm: &[BlockId], from: BlockId) -> bool {
    let in_arm: HashSet<BlockId> = arm.iter().copied().collect();
    let copies = func.blocks.len() - arm.len();
    func.blocks[..copies].iter().all(|b| {
        successors(&b.term)
            .filter(|s| in_arm.contains(s))
            .all(|s| in_arm.contains(&b.id) || (b.id == from && s == arm[0]))
    })
}

/// The double arm is now entered only from the flag test, past an int32
/// tag: in it the tag reads `true`, so its decode is the int32 one. When
/// the addend holds the value the tag tested, it is a number there and
/// its number test goes.
fn known_int(func: &mut Function, arm: &[BlockId], t: &PairTest, cells: &HashSet<ValueId>) {
    let mut op_map: HashMap<ValueId, Operand> = HashMap::default();
    op_map.insert(t.tag, Operand::ConstBool(true));
    let tested = still_tested(func, arm, t, cells);
    for b in arm.iter().filter(|_| tested) {
        for inst in &func.blocks[b.0 as usize].insts {
            if let (Some(r), InstKind::AnyIsNumber(op)) = (inst.result, &inst.kind)
                && *op == t.addend
            {
                op_map.insert(r, Operand::ConstBool(true));
            }
        }
    }
    for b in arm {
        let block = &mut func.blocks[b.0 as usize];
        for inst in &mut block.insts {
            rewrite_operands(&mut inst.kind, &op_map);
            if let InstKind::Select(ty, Operand::ConstBool(c), x, y) = inst.kind {
                inst.kind = InstKind::Copy(ty, if c { x } else { y });
            }
        }
        let term = std::mem::replace(&mut block.term, Terminator::Unreachable);
        block.term = fold_const(remap_term_operand(term, &op_map));
    }
}

/// Whether the addend holds in `arm` the value the tag tested: it has one
/// def, or it is a cell the tag's block tests after its last def there
/// and no block of the arm defines. The arm is entered only through that
/// block.
fn still_tested(func: &Function, arm: &[BlockId], t: &PairTest, cells: &HashSet<ValueId>) -> bool {
    let Operand::Value(a) = t.addend else {
        return true;
    };
    if !cells.contains(&a) {
        return true;
    }
    let insts = &func.blocks[t.at.0 as usize].insts;
    let Some(k) = insts.iter().position(|i| i.result == Some(t.tag)) else {
        return false;
    };
    let defines = |i: &torajs_core::ssa::Inst| i.result == Some(a);
    !insts[k..].iter().any(defines)
        && !(arm.iter())
            .flat_map(|b| func.blocks[b.0 as usize].insts.iter())
            .any(defines)
}

fn fold_const(term: Terminator) -> Terminator {
    match term {
        Terminator::CondBr {
            cond: Operand::ConstBool(c),
            then_blk,
            else_blk,
        } => Terminator::Br(if c { then_blk } else { else_blk }),
        term => term,
    }
}

/// Moves each list of blocks, in its order, to just before its block.
/// Layout keeps the lower-placed of two arms it cannot rank in front:
/// the double arm's copy goes in front of the flag test, which falls
/// through into the int arm, in front of the double arm the flag test
/// reaches. Every block moved and every one it moves in front of is
/// one the install made.
fn place(func: &mut Function, moves: &[(Vec<u32>, u32)]) {
    let mut order: Vec<u32> = (0..func.blocks.len() as u32).collect();
    for (moved, before) in moves {
        order.retain(|b| !moved.contains(b));
        let at = order
            .iter()
            .position(|b| b == before)
            .expect("a placed block");
        order.splice(at..at, moved.iter().copied());
    }
    let mut remap = vec![0u32; order.len()];
    for (new, &old) in order.iter().enumerate() {
        remap[old as usize] = new as u32;
    }
    let mut by_id: Vec<Option<Block>> = func.blocks.drain(..).map(Some).collect();
    for &old in &order {
        let mut block = by_id[old as usize].take().expect("each block once");
        block.id = BlockId(remap[old as usize]);
        match &mut block.term {
            Terminator::Br(t) => t.0 = remap[t.0 as usize],
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => {
                then_blk.0 = remap[then_blk.0 as usize];
                else_blk.0 = remap[else_blk.0 as usize];
            }
            Terminator::Ret(_) | Terminator::Unreachable => {}
        }
        func.blocks.push(block);
    }
}

fn pair_test(func: &Function, b: BlockId, flags: &HashSet<ValueId>) -> Option<PairTest> {
    let block = &func.blocks[b.0 as usize];
    let Terminator::CondBr {
        cond: Operand::Value(c),
        then_blk,
        else_blk,
    } = block.term
    else {
        return None;
    };
    let k = block.insts.iter().position(|i| i.result == Some(c))?;
    let InstKind::BinOp(BinOp::And, p, q) = block.insts[k].kind else {
        return None;
    };
    let is_flag = |o: Operand| match o {
        Operand::Value(v) => flags.contains(&v),
        _ => false,
    };
    let (flag, tag) = match (p, q) {
        (f, Operand::Value(t)) if is_flag(f) && !flags.contains(&t) => (f, t),
        (Operand::Value(t), f) if is_flag(f) && !flags.contains(&t) => (f, t),
        _ => return None,
    };
    let addend = (func.blocks.iter())
        .flat_map(|b| b.insts.iter())
        .find_map(|i| match i.kind {
            InstKind::AnyIsInt32(op) if i.result == Some(tag) => Some(op),
            _ => None,
        })?;
    Some(PairTest {
        at: b,
        k,
        flag,
        tag,
        addend,
        int_arm: then_blk,
        dbl_arm: else_blk,
    })
}

/// Whether the `and` is read anywhere but its branch. Only a block the
/// install made reads a value of the fast copy.
fn read_elsewhere(func: &Function, t: &PairTest, made: usize) -> bool {
    let c = func.blocks[t.at.0 as usize].insts[t.k].result;
    func.blocks[made..].iter().any(|b| {
        let mut hit = b.id != t.at && term_operand_value(&b.term) == c;
        for inst in &b.insts {
            visit_value_operands(&inst.kind, |v| hit |= Some(v) == c);
        }
        hit
    })
}

/// What `from` reaches in the fast copy, stopping at `header`.
fn reach(
    func: &Function,
    from: BlockId,
    in_fast: &HashSet<BlockId>,
    header: BlockId,
) -> Vec<BlockId> {
    let mut seen: HashSet<BlockId> = HashSet::default();
    let mut order = Vec::new();
    let mut work = vec![from];
    while let Some(b) = work.pop() {
        if b == header || !in_fast.contains(&b) || !seen.insert(b) {
            continue;
        }
        order.push(b);
        work.extend(successors(&func.blocks[b.0 as usize].term));
    }
    order
}

/// The blocks only the double arm runs, its entry first.
fn only_from(
    func: &Function,
    t: &PairTest,
    in_fast: &HashSet<BlockId>,
    header: BlockId,
) -> Vec<BlockId> {
    let int: HashSet<BlockId> = reach(func, t.int_arm, in_fast, header)
        .into_iter()
        .collect();
    let mut arm = reach(func, t.dbl_arm, in_fast, header);
    arm.retain(|b| !int.contains(b));
    arm
}

/// Appends a copy of `arm` reading `tag` as `false`; its own values
/// renamed, its cells kept. None when a block outside the arm reads a
/// value it defines once.
fn copy_arm(
    func: &mut Function,
    arm: &[BlockId],
    cells: &HashSet<ValueId>,
    tag: ValueId,
    made: usize,
) -> Option<BlockId> {
    let in_arm: HashSet<BlockId> = arm.iter().copied().collect();
    let own: HashSet<ValueId> = (arm.iter())
        .flat_map(|b| func.blocks[b.0 as usize].insts.iter())
        .filter_map(|i| i.result.filter(|r| !cells.contains(r)))
        .collect();
    let outside_read = func.blocks[made..]
        .iter()
        .filter(|b| !in_arm.contains(&b.id))
        .any(|b| {
            let mut hit = term_operand_value(&b.term).is_some_and(|v| own.contains(&v));
            for inst in &b.insts {
                visit_value_operands(&inst.kind, |v| hit |= own.contains(&v));
            }
            hit
        });
    if outside_read {
        return None;
    }
    let mut op_map: HashMap<ValueId, Operand> = HashMap::default();
    op_map.insert(tag, Operand::ConstBool(false));
    let mut own: Vec<ValueId> = own.into_iter().collect();
    own.sort_by_key(|v| v.0);
    for r in own {
        let ty = func.values[r.0 as usize].ty;
        op_map.insert(r, Operand::Value(push_value(&mut func.values, ty)));
    }
    let base = func.blocks.len() as u32;
    let blocks: HashMap<BlockId, BlockId> = (arm.iter().enumerate())
        .map(|(k, b)| (*b, BlockId(base + k as u32)))
        .collect();
    for b in arm {
        let src = func.blocks[b.0 as usize].clone();
        let insts = (src.insts.into_iter())
            .map(|mut inst| {
                if let Some(Operand::Value(fresh)) = inst.result.and_then(|r| op_map.get(&r)) {
                    inst.result = Some(*fresh);
                }
                rewrite_operands(&mut inst.kind, &op_map);
                if let InstKind::Select(ty, Operand::ConstBool(c), t, e) = inst.kind {
                    inst.kind = InstKind::Copy(ty, if c { t } else { e });
                }
                inst
            })
            .collect();
        let term = fold_const(retarget(remap_term_operand(src.term, &op_map), &blocks));
        func.blocks.push(Block {
            id: blocks[b],
            insts,
            term,
        });
    }
    Some(blocks[&arm[0]])
}
