//! Half-slot live segments and def sites of the copy candidates, and
//! the interference tests over them.

use torajs_core::ssa::Function;

use super::Segments;
use crate::live_ranges::walk_half_slots;
use crate::liveness_blocks::BlockLiveness;

pub(super) fn overlaps(a: &[(u32, u32)], b: &[(u32, u32)]) -> bool {
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].1 < b[j].0 {
            i += 1;
        } else if b[j].1 < a[i].0 {
            j += 1;
        } else {
            return true;
        }
    }
    false
}

/// The candidates' live segments and def sites, indexed like the
/// candidates: `slot[v]` is value `v`'s candidate index, `NONE` for a
/// value that is not one. Each list sits in one buffer shared by all
/// candidates: a growing vector per candidate would cost an allocation
/// per doubling.
pub(super) struct Live {
    /// Candidate `i`'s segments are `segs[seg_at[i]..seg_at[i + 1]]`:
    /// half-slot ranges where it holds a live value, ascending.
    seg_at: Vec<u32>,
    segs: Segments,
    /// Likewise, the write half-slots of its defs, ascending.
    def_at: Vec<u32>,
    defs: Vec<u32>,
}

impl Live {
    pub(super) fn segs(&self, i: usize) -> &[(u32, u32)] {
        &self.segs[self.seg_at[i] as usize..self.seg_at[i + 1] as usize]
    }

    pub(super) fn defs(&self, i: usize) -> &[u32] {
        &self.defs[self.def_at[i] as usize..self.def_at[i + 1] as usize]
    }
}

pub(super) const NONE: u32 = u32::MAX;

/// One backward walk gives both: every def of a candidate opens a range
/// at its write half-slot `2p + 1`, the only odd start a range can have
/// (a range live into a block starts at the block's read half-slot).
/// The walk hands each block's ranges in descending order of start and
/// the blocks in ascending slot order, so reading each block backward
/// leaves every list ascending.
pub(super) fn live_segments(
    func: &Function,
    blocks: &BlockLiveness,
    slot: &[u32],
    cands: usize,
) -> Live {
    // `(candidate, range)` in list order, grouped by candidate below
    let mut found: Vec<(u32, (u32, u32))> = Vec::new();
    walk_half_slots(
        func,
        blocks,
        |v| slot[v as usize] != NONE,
        |_, block| {
            for &(v, lo, hi) in block.iter().rev() {
                found.push((slot[v as usize], (lo, hi)));
            }
        },
    );
    let mut seg_at = vec![0u32; cands + 1];
    let mut def_at = vec![0u32; cands + 1];
    for &(i, (lo, _)) in &found {
        seg_at[i as usize + 1] += 1;
        def_at[i as usize + 1] += lo % 2;
    }
    for i in 0..cands {
        seg_at[i + 1] += seg_at[i];
        def_at[i + 1] += def_at[i];
    }
    let mut segs = vec![(0, 0); found.len()];
    let mut defs = vec![0; def_at[cands] as usize];
    let (mut seg_fill, mut def_fill) = (seg_at.clone(), def_at.clone());
    for &(i, (lo, hi)) in &found {
        let i = i as usize;
        segs[seg_fill[i] as usize] = (lo, hi);
        seg_fill[i] += 1;
        if lo % 2 == 1 {
            defs[def_fill[i] as usize] = lo;
            def_fill[i] += 1;
        }
    }
    Live {
        seg_at,
        segs,
        def_at,
        defs,
    }
}

/// Whether some position of `points` (ascending) falls inside a range
/// of `segs` (sorted, disjoint).
pub(super) fn any_inside(points: &[u32], segs: &[(u32, u32)]) -> bool {
    let mut j = 0;
    for &p in points {
        while j < segs.len() && segs[j].1 < p {
            j += 1;
        }
        if j < segs.len() && segs[j].0 <= p {
            return true;
        }
    }
    false
}

/// The sorted union of two segment lists, overlapping and adjacent
/// ranges merged, into `out` (cleared first).
pub(super) fn union_into(a: &[(u32, u32)], b: &[(u32, u32)], out: &mut Segments) {
    out.clear();
    out.reserve(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        let next = if j == b.len() || (i < a.len() && a[i] < b[j]) {
            i += 1;
            a[i - 1]
        } else {
            j += 1;
            b[j - 1]
        };
        match out.last_mut() {
            Some(last) if next.0 <= last.1 + 1 => last.1 = last.1.max(next.1),
            _ => out.push(next),
        }
    }
}

/// The sorted merge of two ascending lists, into `out` (cleared first).
pub(super) fn merge_into(a: &[u32], b: &[u32], out: &mut Vec<u32>) {
    out.clear();
    out.reserve(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] <= b[j] {
            out.push(a[i]);
            i += 1;
        } else {
            out.push(b[j]);
            j += 1;
        }
    }
    out.extend_from_slice(&a[i..]);
    out.extend_from_slice(&b[j..]);
}
