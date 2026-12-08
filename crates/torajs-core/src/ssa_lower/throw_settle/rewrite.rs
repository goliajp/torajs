//! The checks T did not keep leave the bodies as if they had never been
//! emitted: the three instructions of the probe go, the block the code
//! after the check went on in is merged back into the check's block,
//! the other blocks the check made (its throw side) are removed and
//! the later blocks move up, and the entry's slots only those blocks
//! used go with them. Blocks no path reached before the rewrite stay,
//! as they do with the switch off. The call holds follow the same block
//! map.

use std::collections::HashMap;

use super::dump::Out;
use crate::ssa::call_hold::{CallHold, HoldGuard};
use crate::ssa::{
    Block, BlockId, FuncId, Function, IPred, Inst, InstKind, Kernel, Module, Operand,
    THROW_ACTIVE_SYM, Terminator, ThrowCheck, ThrowLedger, Type, visit_terminator_values,
    visit_value_operands,
};

/// Per function and check: the check's block still ends in the branch
/// on its probe, whose three values nothing else reads.
pub(super) fn shapes(module: &Module, ledgers: &[Option<Box<ThrowLedger>>]) -> Vec<Vec<bool>> {
    let mut out = Vec::with_capacity(ledgers.len());
    for (f, l) in module.funcs.iter().zip(ledgers) {
        let Some(l) = l else {
            out.push(Vec::new());
            continue;
        };
        let uses = uses(f);
        out.push(
            l.checks
                .iter()
                .map(|c| c.always || probe_at(f, c, &uses).is_some())
                .collect(),
        );
    }
    out
}

fn uses(f: &Function) -> Vec<u32> {
    let mut n = vec![0u32; f.values.len()];
    for b in &f.blocks {
        for i in &b.insts {
            visit_value_operands(&i.kind, |v| n[v.0 as usize] += 1);
        }
        visit_terminator_values(&b.term, |v| n[v.0 as usize] += 1);
    }
    n
}

/// Where the check's probe starts in its block. Instructions a later
/// step moved into the block after the probe (the entry block's
/// hoisted slots) may follow it; nothing may read its values.
fn probe_at(f: &Function, c: &ThrowCheck, uses: &[u32]) -> Option<usize> {
    let b = f.blocks.get(c.at.0 as usize)?;
    let Terminator::CondBr {
        cond: Operand::Value(cv),
        then_blk,
        else_blk,
    } = &b.term
    else {
        return None;
    };
    if (*then_blk, *else_blk) != (c.on_throw, c.on_clear) {
        return None;
    }
    let at = b
        .insts
        .iter()
        .position(|i| i.result == Some(*cv))?
        .checked_sub(2)?;
    let [g, l, i] = &b.insts[at..at + 3] else {
        return None;
    };
    let (Some(gv), Some(lv)) = (g.result, l.result) else {
        return None;
    };
    let flag = matches!(&g.kind, InstKind::GlobalRef(s) if s.as_str() == THROW_ACTIVE_SYM);
    let load = matches!(&l.kind,
        InstKind::Load(Type::I64, Operand::Value(p), 0) if *p == gv);
    let cmp = matches!(&i.kind,
        InstKind::ICmp(IPred::Ne, Operand::Value(x), Operand::ConstI64(0)) if *x == lv);
    let one = |v: crate::ssa::ValueId| uses[v.0 as usize] == 1;
    (flag && load && cmp && one(gv) && one(lv) && one(*cv)).then_some(at)
}

/// Each block's new number once the rewrite folded the dropped checks
/// away; `None` for a block it removed.
type BlockMap = Vec<Option<u32>>;

/// Rewrites the dropped checks; answers how many calls of `mark` the
/// removed blocks held.
pub(super) fn run(
    module: &mut Module,
    ledgers: &[Option<Box<ThrowLedger>>],
    (shape, kept): (&[Vec<bool>], &[Vec<bool>]),
    mark: Option<Kernel>,
    out: &mut Out,
) -> usize {
    let mut moved = HashMap::new();
    let mut marks = 0;
    for (i, l) in ledgers.iter().enumerate() {
        let Some(l) = l else { continue };
        let f = &mut module.funcs[i];
        let drop: Vec<&ThrowCheck> = (l.checks.iter().enumerate())
            .filter(|(ci, c)| !c.always && shape[i][*ci] && !kept[i][*ci])
            .map(|(_, c)| c)
            .collect();
        if drop.is_empty() {
            continue;
        }
        if f.origin.is_rt_body() {
            out.issue("rt-body-rewritten", &[&f.name.as_str()]);
        }
        let cut = cut_blocks(f, &drop);
        if let Some(b) = entered_cut(f, &drop, &cut) {
            out.issue("kept-into-cut", &[&f.name.as_str(), &b]);
            continue;
        }
        out.step("rewritten", drop.len() as u64);
        out.step("rewritten-fns", 1);
        let before = uses(f);
        let (to, gone) = fold(f, &drop, &cut, out);
        out.step("slots-removed", lone_slots(f, &before));
        marks += calls_of(&gone, mark);
        out.step("blocks-removed", gone.len() as u64);
        moved.insert(FuncId(i as u32), to);
    }
    renumber_holds(module, &moved, out);
    marks
}

/// The blocks on the throw side of a dropped check.
fn cut_blocks(f: &Function, drop: &[&ThrowCheck]) -> Vec<bool> {
    let mut cut = vec![false; f.blocks.len()];
    for c in drop {
        for b in c.throw_side.0.0..c.throw_side.1.0 {
            cut[b as usize] |= c.on_throw_side(b);
        }
    }
    cut
}

/// A block the rewrite keeps whose terminator leads onto a dropped
/// check's throw side, other than the check's own branch.
fn entered_cut(f: &Function, drop: &[&ThrowCheck], cut: &[bool]) -> Option<u32> {
    let mut checked = vec![false; f.blocks.len()];
    for c in drop {
        checked[c.at.0 as usize] = true;
    }
    let into = |t: &BlockId| cut[t.0 as usize];
    (0..f.blocks.len())
        .filter(|b| !cut[*b] && !checked[*b])
        .find(|b| match &f.blocks[*b].term {
            Terminator::Br(t) => into(t),
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => into(then_blk) || into(else_blk),
            Terminator::Ret(_) | Terminator::Unreachable => false,
        })
        .map(|b| b as u32)
}

/// Folds the dropped checks of `f` away; answers the block map and the
/// removed blocks.
fn fold(
    f: &mut Function,
    drop: &[&ThrowCheck],
    cut: &[bool],
    out: &mut Out,
) -> (BlockMap, Vec<Block>) {
    let n = f.blocks.len();
    let uses = uses(f);
    // the clear side merged into each check's block
    let mut then: Vec<Option<usize>> = vec![None; n];
    let mut merged = vec![false; n];
    for c in drop {
        // a check on the throw side of another dropped one goes with it
        if cut[c.at.0 as usize] {
            continue;
        }
        let at = probe_at(f, c, &uses).expect("the shape held");
        let b = &mut f.blocks[c.at.0 as usize];
        if at + 3 != b.insts.len() {
            out.step("probe-not-last", 1);
        }
        b.insts.drain(at..at + 3);
        then[c.at.0 as usize] = Some(c.on_clear.0 as usize);
        merged[c.on_clear.0 as usize] = true;
    }
    out.step("clear-entered", clear_entered(f, &then, &merged, cut));
    let mut old: Vec<Option<Block>> = std::mem::take(&mut f.blocks)
        .into_iter()
        .map(Some)
        .collect();
    let mut to: BlockMap = vec![None; n];
    for b in (0..n).filter(|b| !cut[*b] && !merged[*b]) {
        let id = f.blocks.len() as u32;
        let mut blk = old[b].take().expect("a block placed once");
        to[b] = Some(id);
        let mut cur = b;
        while let Some(next) = then[cur] {
            let mut clear = old[next].take().expect("a clear side merged once");
            blk.insts.append(&mut clear.insts);
            blk.term = clear.term;
            to[next] = Some(id);
            cur = next;
        }
        blk.id = BlockId(id);
        f.blocks.push(blk);
    }
    let unplaced = (merged.iter().zip(&to)).filter(|(m, t)| **m && t.is_none());
    assert!(unplaced.count() == 0, "a clear side left unmerged");
    let new = |t: &mut BlockId| t.0 = to[t.0 as usize].expect("an edge into a kept block");
    for blk in &mut f.blocks {
        match &mut blk.term {
            Terminator::Br(t) => new(t),
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => {
                new(then_blk);
                new(else_blk);
            }
            Terminator::Ret(_) | Terminator::Unreachable => {}
        }
    }
    (to, old.into_iter().flatten().collect())
}

/// Removes the entry block's slots only the removed blocks read or
/// wrote: lowering made them for a throw side, and makes none when the
/// check is never emitted.
fn lone_slots(f: &mut Function, before: &[u32]) -> u64 {
    let after = uses(f);
    let lone = |i: &Inst| {
        let slot = matches!(i.kind, InstKind::Alloca(_) | InstKind::AllocaBytes(_));
        slot && i
            .result
            .is_some_and(|r| before[r.0 as usize] > 0 && after[r.0 as usize] == 0)
    };
    let entry = &mut f.blocks[0].insts;
    let n = entry.len();
    entry.retain(|i| !lone(i));
    (n - entry.len()) as u64
}

/// Edges into a clear side from a kept block other than its check's:
/// they now lead to the block it was merged into, as they did when the
/// check was never emitted.
fn clear_entered(f: &Function, then: &[Option<usize>], merged: &[bool], cut: &[bool]) -> u64 {
    let mut n = 0;
    for (b, blk) in f.blocks.iter().enumerate().filter(|(b, _)| !cut[*b]) {
        let mut edge = |t: &BlockId| {
            let t = t.0 as usize;
            n += u64::from(merged[t] && then[b] != Some(t));
        };
        match &blk.term {
            Terminator::Br(t) => edge(t),
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => {
                edge(then_blk);
                edge(else_blk);
            }
            Terminator::Ret(_) | Terminator::Unreachable => {}
        }
    }
    n
}

fn calls_of(blocks: &[Block], k: Option<Kernel>) -> usize {
    let Some(k) = k else { return 0 };
    let insts = blocks.iter().flat_map(|b| b.insts.iter());
    insts
        .filter(|i| matches!(&i.kind, InstKind::Call(t, _) if t.fid() == k.fid()))
        .count()
}

enum Guard {
    Kept(HoldGuard),
    Gone,
    Half,
}

/// A piece the rewrite kept whole, renumbered; one it removed whole is
/// gone; any other is half.
fn guard(g: &HoldGuard, to: &BlockMap) -> Guard {
    let new = |b: u32| to[b as usize];
    let blocks = || [g.at.0, g.join.0].into_iter().chain(g.body.0..g.body.1);
    if blocks().all(|b| new(b).is_none()) {
        return Guard::Gone;
    }
    let start = new(g.body.0);
    let len = g.body.1 - g.body.0;
    let run = start.is_some_and(|s| (g.body.0..g.body.1).all(|b| new(b) == Some(s + b - g.body.0)));
    match (new(g.at.0), new(g.join.0), start) {
        (Some(at), Some(join), Some(s)) if run => Guard::Kept(HoldGuard {
            at: crate::ssa::BlockId(at),
            body: (s, s + len),
            join: crate::ssa::BlockId(join),
        }),
        _ => Guard::Half,
    }
}

fn renumber_holds(module: &mut Module, moved: &HashMap<FuncId, BlockMap>, out: &mut Out) {
    for (fid, holds) in module.call_holds.iter_mut() {
        let Some(to) = moved.get(fid) else { continue };
        let name = module.funcs[fid.0 as usize].name.as_str();
        holds.retain_mut(|h| match guard(&h.take, to) {
            Guard::Gone => {
                out.step("holds-dropped", 1);
                false
            }
            Guard::Half => {
                out.issue("holds-half", &[&name, &"take"]);
                true
            }
            Guard::Kept(g) => {
                h.take = g;
                renumber_drops(h, to, name, out);
                true
            }
        });
    }
}

fn renumber_drops(h: &mut CallHold, to: &BlockMap, name: &str, out: &mut Out) {
    let mut at = Vec::with_capacity(h.drops.len());
    let mut drops = Vec::with_capacity(h.drops.len());
    for d in &h.drops {
        match guard(d, to) {
            Guard::Kept(g) => {
                at.push(Some(drops.len()));
                drops.push(g);
            }
            Guard::Gone => {
                out.step("hold-drops-gone", 1);
                at.push(None);
            }
            Guard::Half => {
                out.issue("holds-half", &[&name, &"drop"]);
                at.push(Some(drops.len()));
                drops.push(*d);
            }
        }
    }
    h.drops = drops;
    h.ends = h.ends.iter().filter_map(|e| at[*e]).collect();
}
