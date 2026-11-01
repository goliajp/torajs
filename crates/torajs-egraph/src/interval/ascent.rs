//! The end of a round of the ascent: every cell and element point
//! steps from the join of its defs.
//!
//! A cell's join is over the values its defs in reached blocks last
//! gave, which the memo holds, so a round only joins again the cells
//! one of whose defs gave a new value. A cell is stepped while
//! ascending only when that join changed since its last step, when its
//! last step moved it, or when it is a counter (its cap reads other
//! cells): otherwise its last step widened the same join against the
//! same fact and left it as it was, and widening `old` by a join that
//! `old` already contains gives `old` again whatever the round and the
//! thresholds. The first narrowing round steps every cell; a later one
//! skips a cell on the same terms, since narrowing `old` by the join
//! that last narrowed it to `old` gives `old` again. An element point
//! is stepped on the same terms, its join being over the facts of the
//! operands stored into it.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{Function, Operand, ValueId};

use super::elem::ElemPoints;
use super::horizon::Horizon;
use super::lookup;
use super::memo::Memo;
use super::state::State;
use super::transfer::AbsVal;
use super::widen::step;

/// The cells of a function and how each one's join stands.
pub(super) struct Cells {
    ids: Vec<ValueId>,
    /// per value, its cell's slot, `u32::MAX` for none
    pub(super) slot: Vec<u32>,
    /// cell `k`'s defs, as the memo indexes instructions, are
    /// `defs[start[k]..start[k + 1]]`
    start: Vec<u32>,
    defs: Vec<u32>,
    /// per cell, a def gave a new value since the cell last stepped
    pub(super) dirty: Vec<bool>,
    /// per cell, its last step moved it
    moved: Vec<bool>,
    /// per cell, it is a counter, whose cap reads other cells
    counter: Vec<bool>,
    /// the last round stepped was a narrowing one
    narrowed: bool,
    /// the cells a step moved and where to, kept between rounds
    stepped: Vec<(ValueId, AbsVal)>,
    pub(super) block_defs: BlockCellDefs,
}

/// Per block, its instructions that define a cell, by index in the
/// block, in order.
pub(super) struct BlockCellDefs {
    start: Vec<u32>,
    at: Vec<u32>,
}

impl BlockCellDefs {
    pub(super) fn of(&self, bi: usize) -> &[u32] {
        &self.at[self.start[bi] as usize..self.start[bi + 1] as usize]
    }
}

impl Cells {
    pub(super) fn new(
        cells: &HashSet<ValueId>,
        func: &Function,
        memo: &Memo,
        horizon: &Horizon,
    ) -> Self {
        let mut ids: Vec<ValueId> = cells.iter().copied().collect();
        ids.sort_unstable_by_key(|v| v.0);
        let mut slot = vec![u32::MAX; func.values.len()];
        for (k, c) in ids.iter().enumerate() {
            slot[c.0 as usize] = k as u32;
        }
        // (slot, instruction), grouped by slot below
        let mut at: Vec<(u32, u32)> = Vec::new();
        let mut block_defs = BlockCellDefs {
            start: vec![0],
            at: Vec::new(),
        };
        for (bi, block) in func.blocks.iter().enumerate() {
            for (j, inst) in block.insts.iter().enumerate() {
                if let Some(r) = inst.result
                    && slot[r.0 as usize] != u32::MAX
                {
                    at.push((slot[r.0 as usize], memo.index(bi, j)));
                    block_defs.at.push(j as u32);
                }
            }
            block_defs.start.push(block_defs.at.len() as u32);
        }
        at.sort_unstable();
        let mut start = vec![0u32; ids.len() + 1];
        for &(k, _) in &at {
            start[k as usize + 1] += 1;
        }
        for k in 0..ids.len() {
            start[k + 1] += start[k];
        }
        let n = ids.len();
        Cells {
            counter: ids.iter().map(|c| horizon.is_counter(*c)).collect(),
            ids,
            slot,
            start,
            defs: at.into_iter().map(|(_, i)| i).collect(),
            dirty: vec![true; n],
            moved: vec![false; n],
            narrowed: false,
            stepped: Vec::new(),
            block_defs,
        }
    }

    /// The join of what cell `k`'s defs last gave, `None` while no
    /// reached block has written it.
    fn join(&self, k: usize, memo: &Memo) -> Option<AbsVal> {
        let defs = &self.defs[self.start[k] as usize..self.start[k + 1] as usize];
        defs.iter()
            .filter_map(|&i| memo.last(i))
            .reduce(|a, b| a.join(b))
    }

    /// Step the cells whose step can move them; whether one moved.
    /// Every cell steps from the same state: a counter's cap reads its
    /// init cells, so updating in place would let map order decide
    /// which of them it sees.
    pub(super) fn step(
        &mut self,
        state: &mut State,
        memo: &mut Memo,
        horizon: &Horizon,
        (narrowing, round, thresholds): (bool, usize, &[i128]),
    ) -> bool {
        let mut stepped = std::mem::take(&mut self.stepped);
        let every = narrowing && !self.narrowed;
        self.narrowed = narrowing;
        for k in 0..self.ids.len() {
            if !(every || self.dirty[k] || self.moved[k] || self.counter[k]) {
                continue;
            }
            self.dirty[k] = false;
            let Some(new) = self.join(k, memo) else {
                continue;
            };
            let cell = self.ids[k];
            let old = state.get(&cell).copied().unwrap_or(AbsVal::Bottom);
            let next = step(old, new, narrowing, round, thresholds);
            let capped = horizon.cap(cell, next, state);
            // past the threshold budget a counter whose cap still
            // moves takes the uncapped bound: the cap follows an init
            // that is itself growing, one horizon a round, and two
            // counters seeding each other would climb toward the end
            // of i64 that way for thousands of rounds
            let next = if narrowing || round < super::MAX_ASCEND || capped == old {
                capped
            } else {
                next
            };
            self.moved[k] = next != old;
            if next != old {
                stepped.push((cell, next));
            }
        }
        let moved = !stepped.is_empty();
        for (cell, next) in stepped.drain(..) {
            state.insert(cell, next);
            memo.moved(cell);
        }
        self.stepped = stepped;
        moved
    }
}

/// How each element point's last step stands, indexed like
/// `ElemPoints::writes`.
pub(super) struct ElemSteps {
    /// per point, the stamp of its last step (`None` before the first)
    /// and whether that step moved it
    last: Vec<Option<(u32, bool)>>,
    /// the last round stepped was a narrowing one
    narrowed: bool,
}

impl ElemSteps {
    pub(super) fn new(elems: &ElemPoints) -> Self {
        ElemSteps {
            last: vec![None; elems.writes.len()],
            narrowed: false,
        }
    }

    /// Step every element point whose step can move it from the join of
    /// what is stored into it; whether one moved.
    pub(super) fn step(
        &mut self,
        elems: &ElemPoints,
        elem_state: &mut HashMap<ValueId, AbsVal>,
        state: &State,
        memo: &mut Memo,
        (narrowing, round, thresholds): (bool, usize, &[i128]),
    ) -> bool {
        let every = narrowing && !self.narrowed;
        self.narrowed = narrowing;
        let mut changed = false;
        for ((root, ws), last) in elems.writes.iter().zip(&mut self.last) {
            if !every
                && let Some((at, false)) = *last
                && !ws
                    .iter()
                    .any(|op| matches!(op, Operand::Value(v) if memo.moved_since(*v, at)))
            {
                continue;
            }
            let new = ws
                .iter()
                .fold(AbsVal::Bottom, |acc, op| acc.join(lookup(op, state, &[])));
            let old = elem_state.get(root).copied().unwrap_or(AbsVal::Bottom);
            let next = step(old, new, narrowing, round, thresholds);
            *last = Some((memo.now(), next != old));
            if next != old {
                elem_state.insert(*root, next);
                memo.elems_moved();
                changed = true;
            }
        }
        changed
    }
}
