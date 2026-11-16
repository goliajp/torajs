//! What the frame's trace reports while the function is parked at a
//! suspension point: the frame words holding the values the body owns
//! there.
//!
//! The lowering lists those values on each suspension (its `held`
//! operands: owned locals, the temps a throw would release, the
//! operand a direct await keeps). Each is found in the frame as the
//! word of the cell it crossed in: its own slot when it was demoted,
//! the local's slot it was just read from, or a slot that lives in the
//! frame. A held value that crosses in no word is not the body's to
//! release once it lands, and is not reported. A value listed twice
//! is two references, reported twice.
//!
//! The capture boxes the body holds come as a list of their own (the
//! suspension's `boxes`), as the value-word pointers compiled code
//! keeps. Each is found the same way (mostly as the spilled copy read
//! in the cut block, `read_from`; as its own slot when the box was made
//! in that block), and must be: the exit a cancelled frame runs uses
//! every one, so each crosses the point, and a box the trace missed
//! would leak with a collected frame. The trace reports such a word as
//! the box (the pointer less `VALUE_OFF`), skipping a null one: that
//! is an edge the collector has cut.
//!
//! A word is reported only where it is known to hold the value at the
//! park: a reported word whose value was replaced would have the
//! collector take one reference too many off whatever it holds now.
//! So the cell must not be written between the read (or the store)
//! and the park, and a store the value was forwarded from must
//! dominate the park. A slot that lives in the frame may also be
//! written through its address, so for one of those a use of the
//! address or a call in between counts as a write.

use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::id_hash::HashMap;
use torajs_core::ssa::{
    BlockId, Function, InstKind, Operand, Terminator, Type, ValueId, lowers_to_call,
    visit_value_operands,
};

use super::cut::Point;
use super::frame::Layout;

/// A frame word a point keeps: its offset, and whether it holds a
/// capture box's value-word pointer rather than a cell.
pub(super) type Word = (u64, bool);

/// Per point, the frame words it keeps.
pub(super) fn point_words(
    f: &Function,
    points: &[Point],
    slots: &HashMap<ValueId, ValueId>,
    layout: &Layout,
    cells: &[Vec<(ValueId, u64, Type)>],
) -> Vec<Vec<Word>> {
    let mut def: HashMap<ValueId, (usize, usize)> = HashMap::default();
    let mut stored: HashMap<ValueId, Vec<(ValueId, usize, usize)>> = HashMap::default();
    for (bi, b) in f.blocks.iter().enumerate() {
        for (ii, i) in b.insts.iter().enumerate() {
            if let Some(r) = i.result {
                def.insert(r, (bi, ii));
            }
            if let InstKind::Store(Operand::Value(v), Operand::Value(a), 0) = i.kind {
                stored.entry(v).or_default().push((a, bi, ii));
            }
        }
    }
    let (succ, pred) = edges(f);
    let dom = DominatorTree::compute(f);
    let held_at = |p: &Point| match f.blocks[p.cut].insts.last().map(|i| &i.kind) {
        Some(InstKind::Suspend(_, _, _, held, boxes)) => (held, boxes),
        _ => unreachable!("a cut block ends at its suspension"),
    };
    (points.iter().zip(cells))
        .map(|(p, cells)| {
            let crossing: HashMap<ValueId, u64> =
                (cells.iter()).map(|&(cell, off, _)| (cell, off)).collect();
            let find = Find {
                f,
                def: &def,
                stored: &stored,
                slots,
                layout,
                crossing: &crossing,
                cut: p.cut,
                succ: &succ,
                to_cut: reach(p.cut, &pred),
                dom: &dom,
            };
            let (held, boxes) = held_at(p);
            let mut words: Vec<Word> = (held.iter())
                .filter_map(|h| match h {
                    Operand::Value(v) => find.word(*v).map(|w| (w, false)),
                    _ => None,
                })
                .collect();
            for b in boxes {
                let w = match b {
                    Operand::Value(v) => find.word(*v),
                    _ => None,
                };
                assert!(
                    w.is_some(),
                    "internal error: `{}` holds capture box {b:?} at a suspension but keeps \
                     it in no frame word",
                    f.name
                );
                words.extend(w.map(|w| (w, true)));
            }
            words
        })
        .collect()
}

struct Find<'a> {
    f: &'a Function,
    def: &'a HashMap<ValueId, (usize, usize)>,
    /// value → the whole-word stores of it: (cell, block, index)
    stored: &'a HashMap<ValueId, Vec<(ValueId, usize, usize)>>,
    slots: &'a HashMap<ValueId, ValueId>,
    layout: &'a Layout,
    /// the cells crossing this point: alloca → frame offset
    crossing: &'a HashMap<ValueId, u64>,
    cut: usize,
    succ: &'a [Vec<usize>],
    /// the blocks that reach the cut block
    to_cut: Vec<bool>,
    dom: &'a DominatorTree,
}

impl Find<'_> {
    fn word(&self, h: ValueId) -> Option<u64> {
        if let Some(slot) = self.slots.get(&h) {
            return self.crossing.get(slot).copied();
        }
        self.read_from(h).or_else(|| self.stored_into(h))
    }

    /// `h` read from a cell that still holds it at the park.
    fn read_from(&self, h: ValueId) -> Option<u64> {
        let &(db, di) = self.def.get(&h)?;
        let InstKind::Load(_, Operand::Value(a), off) = self.f.blocks[db].insts[di].kind else {
            return None;
        };
        if let Some(&base) = self.layout.moved.get(&a) {
            return (!self.written_between(a, db, di, true)).then_some(base + off);
        }
        let word = *self.crossing.get(&a).filter(|_| off == 0)?;
        (!self.written_between(a, db, di, false)).then_some(word)
    }

    /// `h` stored into a cell nothing stores to again before the park
    /// (a read of the cell the e-graph forwarded the store to), by a
    /// store every path to the park passes.
    fn stored_into(&self, h: ValueId) -> Option<u64> {
        let cut = BlockId(self.cut as u32);
        (self.stored.get(&h)?.iter())
            .filter(|&&(_, sb, _)| self.dom.dominates(BlockId(sb as u32), cut))
            .find_map(|&(a, sb, si)| {
                let word = *self.crossing.get(&a)?;
                (!self.written_between(a, sb, si, false)).then_some(word)
            })
    }

    /// May the cell `a` be written on a path from instruction `di` of
    /// block `db` to the park at the end of the cut block? A store to
    /// it is a write; for a cell whose address may be held elsewhere
    /// (`aliased`) so are a use of the address and a call.
    fn written_between(&self, a: ValueId, db: usize, di: usize, aliased: bool) -> bool {
        let writes = |k: &InstKind| match k {
            InstKind::Store(_, Operand::Value(p), _) if *p == a => true,
            InstKind::Load(..) => false,
            // through the address held elsewhere: a call, or another
            // park (other code runs before the body is back)
            k if aliased => {
                let mut used = false;
                visit_value_operands(k, |v| used |= v == a);
                used || lowers_to_call(k)
            }
            _ => false,
        };
        // the cut block's own suspension is the park itself
        let stores = |b: usize, from: usize| {
            let insts = &self.f.blocks[b].insts;
            let end = insts.len() - usize::from(b == self.cut);
            (insts.get(from..end).unwrap_or_default().iter()).any(|i| writes(&i.kind))
        };
        if stores(db, di + 1) {
            return true;
        }
        if db == self.cut {
            return false;
        }
        // blocks reached from `db` that reach the cut block
        let from_def = reach(db, self.succ);
        (0..from_def.len()).any(|b| {
            let between = from_def[b] && (self.to_cut[b] || b == self.cut);
            between && stores(b, 0)
        })
    }
}

/// Each block's successors and predecessors, by position.
fn edges(f: &Function) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
    let n = f.blocks.len();
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut pred: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (b, blk) in f.blocks.iter().enumerate() {
        let to: &[_] = match &blk.term {
            Terminator::Br(t) => &[*t],
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => &[*then_blk, *else_blk],
            _ => &[],
        };
        for t in to {
            succ[b].push(t.0 as usize);
            pred[t.0 as usize].push(b);
        }
    }
    (succ, pred)
}

/// The blocks reached from `start` along `edges` (`start` itself only
/// through a cycle).
fn reach(start: usize, edges: &[Vec<usize>]) -> Vec<bool> {
    let mut seen = vec![false; edges.len()];
    let mut stack: Vec<usize> = edges[start].clone();
    while let Some(b) = stack.pop() {
        if !std::mem::replace(&mut seen[b], true) {
            stack.extend(&edges[b]);
        }
    }
    seen
}
