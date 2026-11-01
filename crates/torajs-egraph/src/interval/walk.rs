//! One block of a round of the ascent: evaluate what has to be
//! evaluated, take the rest from the memo, and mark the cells a def of
//! which gave a new value. A block whose context did not move is walked
//! over its queued instructions alone (see `pending`); the constraints
//! a cell def before one of them killed are killed before it is
//! evaluated, as a walk of every instruction would have.

use std::cell::Cell;

use crate::id_hash::HashMap;

use torajs_core::ssa::{BlockId, Function, InstKind, Operand, Type, ValueId};

use super::ascent::BlockCellDefs;
use super::elem::ElemPoints;
use super::live::Live;
use super::memo::Memo;
use super::state::State;
use super::transfer::{AbsVal, NumFact, eval_inst};
use super::{lookup, opaque_for, square};

pub(super) struct Walk<'r, 'a> {
    pub(super) func: &'r Function,
    /// per value, its cell's slot in `dirty`, `u32::MAX` for none
    pub(super) slot: &'r [u32],
    /// per block, whether a square bound is live in it
    pub(super) squares: &'r [bool],
    pub(super) elems: &'r ElemPoints,
    pub(super) elem_state: &'r HashMap<ValueId, AbsVal>,
    /// the merge ranges this round reads
    pub(super) merged: &'r [Option<NumFact>],
    pub(super) state: &'r mut State,
    /// per cell, whether a def of it gave a new value
    pub(super) dirty: &'r mut [bool],
    /// per block, its instructions that define a cell
    pub(super) cell_defs: &'r BlockCellDefs,
    pub(super) live: &'r mut Live<'a>,
    pub(super) memo: &'r mut Memo,
    /// the roots of the square bounds this round reads
    pub(super) roots: &'r mut Vec<i128>,
}

/// Where the walk of a block stands with its constraints.
struct Entry {
    /// they are entered
    entered: bool,
    /// how many of the block's cell defs (in order) killed theirs
    killed: usize,
}

impl<'r> Walk<'r, '_> {
    /// Walk block `bid`; whether the state of a single def moved. A
    /// block nothing it reads moved in is skipped: its defs would give
    /// what they gave.
    pub(super) fn block(&mut self, bid: BlockId) -> bool {
        let bi = bid.0 as usize;
        if !self.squares[bi] && self.memo.unmoved(bi) {
            return false;
        }
        // the block's constraints are entered once an instruction
        // has to be evaluated, with the cell defs before it killed
        let mut entry = Entry {
            entered: self.squares[bi],
            killed: 0,
        };
        if entry.entered {
            self.live.enter(bid, self.merged);
            square::live_roots(self.live.all(), self.state, self.roots);
        }
        let mut changed = false;
        if self.memo.begin_walk(bi) {
            while let Some(j) = self.memo.next_queued() {
                changed |= self.inst(bid, j, &mut entry);
            }
        } else {
            for j in 0..self.func.blocks[bi].insts.len() {
                self.memo.at(j);
                changed |= self.inst(bid, j, &mut entry);
            }
        }
        self.memo.walked(bi);
        changed
    }

    /// Instruction `j` of block `bid`: evaluate it unless the memo has
    /// its value; whether the state of a single def moved.
    fn inst(&mut self, bid: BlockId, j: usize, entry: &mut Entry) -> bool {
        let bi = bid.0 as usize;
        let func = self.func;
        let inst = &func.blocks[bi].insts[j];
        let Some(r) = inst.result else { return false };
        let k = self.slot[r.0 as usize];
        let reused = self
            .memo
            .reuse(bi, j, &inst.kind, self.elem_root(r).is_some());
        let ev = match reused {
            // a single def's state is the value it was last given,
            // and a cell def's value is already in its join
            Some(_) if k == u32::MAX => return false,
            Some(_) => None,
            None => Some(self.eval(bid, j, entry)),
        };
        if k != u32::MAX {
            if entry.entered {
                self.kill_to(bi, j + 1, entry);
            }
            if let Some((_, true)) = ev {
                self.dirty[k as usize] = true;
            }
            false
        } else if let Some((ev, _)) = ev
            && self.state.get(&r) != Some(&ev)
        {
            self.state.insert(r, ev);
            self.memo.moved(r);
            true
        } else {
            false
        }
    }

    /// Kill what the cell defs of block `bi` above instruction `end`
    /// end in the entered constraints.
    fn kill_to(&mut self, bi: usize, end: usize, entry: &mut Entry) {
        let func = self.func;
        let defs = self.cell_defs.of(bi);
        while let Some(&d) = defs.get(entry.killed)
            && (d as usize) < end
        {
            let r = func.blocks[bi].insts[d as usize].result;
            self.live.kill(r.expect("a cell def has a result"));
            entry.killed += 1;
        }
    }

    /// The element point `r` loads, when it loads a tracked one.
    fn elem_root(&self, r: ValueId) -> Option<&'r ValueId> {
        match self.elems.reads.is_empty() {
            true => None,
            false => self.elems.reads.get(&r),
        }
    }

    /// Evaluate instruction `j` of block `bid`, entering the block's
    /// constraints first unless entered, and record the value; it, and
    /// whether it is other than the last one.
    fn eval(&mut self, bid: BlockId, j: usize, entry: &mut Entry) -> (AbsVal, bool) {
        let func = self.func;
        let bi = bid.0 as usize;
        let inst = &func.blocks[bi].insts[j];
        let r = inst.result.expect("an evaluated instruction has a result");
        if !entry.entered {
            self.live.enter(bid, self.merged);
            entry.entered = true;
        }
        self.kill_to(bi, j, entry);
        let ty = func.values[r.0 as usize].ty;
        let (ev, read) = eval_at(&inst.kind, ty, self.state, self.live);
        // The load of a tracked element answers with the element point
        // rather than the opaque default. Only for numeric results — a
        // pointer element carries no interval and no consumer wants one.
        let ev = match self.elem_root(r) {
            Some(root) if matches!(ty, Type::I64 | Type::F64) => {
                self.elem_state.get(root).copied().unwrap_or(AbsVal::Bottom)
            }
            _ => ev,
        };
        let new = self.memo.record(bid.0 as usize, j, ev, read);
        (ev, new)
    }
}

/// What `kind` yields at the current point of the block `live` holds,
/// and whether it read an operand's fact to say so.
fn eval_at(kind: &InstKind, ty: Type, state: &State, live: &Live) -> (AbsVal, bool) {
    let read = Cell::new(false);
    let env = |op: &Operand| {
        read.set(true);
        lookup(op, state, live.for_operand(op))
    };
    let is_even = |op: &Operand| live.is_even(op);
    let ev = eval_inst(kind, ty, &env, &is_even);
    let ev = if ev == AbsVal::Bottom
        && !matches!(
            kind,
            InstKind::Copy(..)
                | InstKind::Identity(_)
                | InstKind::BinOp(..)
                | InstKind::SiToFp(_)
                | InstKind::FpToSi(_)
                | InstKind::FpToInt32(_)
        ) {
        opaque_for(ty)
    } else {
        ev
    };
    (ev, read.get())
}
