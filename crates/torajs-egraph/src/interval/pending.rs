//! Which instructions of a block a round has to look at again.
//!
//! An instruction is queued when a value it reads as an operand moves.
//! A walk of a block whose constraints and element points did not move
//! since its last walk looks only at the instructions queued in it, in
//! order: any other one reads what it read then and gives what it gave.
//! A move made while walking a block queues a reader below the current
//! instruction into this walk and one at or above it into the next, as
//! the instruction-by-instruction walk would see it.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// No block is being walked.
const NONE: u32 = u32::MAX;

pub(super) struct Pending {
    /// per instruction, whether it is queued
    queued: Vec<bool>,
    /// per block, its queued instructions (by index in the block) that
    /// wait for its next walk
    lists: Vec<Vec<u32>>,
    /// the block being walked, the index of the instruction at hand in
    /// it, and the first instruction's index in the per-instruction
    /// tables
    block: u32,
    pos: u32,
    first: u32,
    /// the walk looks only at queued instructions, which `heap` holds
    sparse: bool,
    heap: BinaryHeap<Reverse<u32>>,
}

impl Pending {
    pub(super) fn new(insts: usize, blocks: usize) -> Self {
        Pending {
            queued: vec![false; insts],
            lists: vec![Vec::new(); blocks],
            block: NONE,
            pos: 0,
            first: 0,
            sparse: false,
            heap: BinaryHeap::new(),
        }
    }

    /// Instruction `j` of block `b`, `i` in the per-instruction tables,
    /// reads a value that moved.
    pub(super) fn queue(&mut self, i: usize, b: u32, j: u32) {
        if self.queued[i] {
            return;
        }
        if b == self.block && j > self.pos {
            // a walk of every instruction reaches it anyway
            if self.sparse {
                self.queued[i] = true;
                self.heap.push(Reverse(j));
            }
            return;
        }
        self.queued[i] = true;
        self.lists[b as usize].push(j);
    }

    /// Start walking block `b`, whose first instruction is `first` in
    /// the per-instruction tables: only its queued instructions when
    /// `sparse`, else every one.
    pub(super) fn begin(&mut self, b: u32, first: u32, sparse: bool) {
        self.block = b;
        self.pos = 0;
        self.first = first;
        self.sparse = sparse;
        let list = &mut self.lists[b as usize];
        for &j in list.iter() {
            if sparse {
                self.heap.push(Reverse(j));
            } else {
                self.queued[(first + j) as usize] = false;
            }
        }
        list.clear();
    }

    /// The next queued instruction of a sparse walk, by index in the
    /// block, in order.
    pub(super) fn next(&mut self) -> Option<usize> {
        let Reverse(j) = self.heap.pop()?;
        self.queued[(self.first + j) as usize] = false;
        self.pos = j;
        Some(j as usize)
    }

    /// A walk of every instruction is at instruction `j`.
    pub(super) fn at(&mut self, j: usize) {
        self.pos = j as u32;
    }

    /// The walk ended.
    pub(super) fn end(&mut self) {
        debug_assert!(self.heap.is_empty());
        self.block = NONE;
    }
}
