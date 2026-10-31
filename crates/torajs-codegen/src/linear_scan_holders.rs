//! Per-register views of the sweep's active set, so that sharing and
//! clearing a register cost the arrival one pass over the active set
//! plus, per register, its own ranges against the register's holders,
//! not a range walk per holder: the order the active set first names
//! registers in (which both break ties by), and, per register, the
//! ranges of all its holders side by side, each naming its holder.
//! Holders of one register are never live at one half-slot (a value
//! joins a held register only where every holder is dead, and a clear
//! evicts every holder the arrival meets), so those ranges stay sorted
//! and disjoint without merging.

use crate::isa::{Arm64, Isa};
use crate::linear_scan_sweep::{Sweep, slot};
use crate::reg::{Fpr, Gpr};

/// One live range of a register's holder, with the holder and the end
/// of its interval.
#[derive(Clone, Copy)]
pub(crate) struct Piece {
    lo: u32,
    hi: u32,
    vid: u32,
    end: u32,
}

const fn gprs(regs: &[Gpr]) -> u64 {
    let (mut m, mut i) = (0u64, 0);
    while i < regs.len() {
        m |= 1 << regs[i].number();
        i += 1;
    }
    m
}

const fn fprs(regs: &[Fpr]) -> u64 {
    let (mut m, mut i) = (0u64, 0);
    while i < regs.len() {
        m |= 1 << (32 + regs[i].number());
        i += 1;
    }
    m
}

const CALLER_GPR: u64 = gprs(Arm64::CALLER_SAVED_SCRATCH);
const CALLEE_GPR: u64 = gprs(Arm64::CALLEE_SAVED_SCRATCH);
const CALLER_FPR: u64 = fprs(Arm64::FP_CALLER_SAVED_SCRATCH);
const CALLEE_FPR: u64 = fprs(Arm64::FP_CALLEE_SAVED_SCRATCH);
const ALL_GPR: u64 = 0xffff_ffff;
const ALL_FPR: u64 = !ALL_GPR;

/// Slots of the asked pool: the arrival's register class, callee-saved
/// or caller-saved.
pub(crate) fn pool_mask(is_fp: bool, callee: bool) -> u64 {
    match (is_fp, callee) {
        (false, true) => CALLEE_GPR,
        (false, false) => CALLER_GPR,
        (true, true) => CALLEE_FPR,
        (true, false) => CALLER_FPR,
    }
}

/// Slots of the arrival's class that may be cleared for it:
/// callee-saved only when `callee_only`.
pub(crate) fn clear_mask(is_fp: bool, callee_only: bool) -> u64 {
    match (is_fp, callee_only) {
        (false, true) => CALLEE_GPR,
        (false, false) => ALL_GPR,
        (true, true) => CALLEE_FPR,
        (true, false) => ALL_FPR,
    }
}

/// `a` without the pieces that end before half-slot `from`, and the
/// ranges `b` of holder `vid` (interval end `end`), sorted by start,
/// into `out` (cleared first).
fn merge(a: &[Piece], from: u32, b: &[(u32, u32)], vid: u32, end: u32, out: &mut Vec<Piece>) {
    let a = &a[a.partition_point(|p| p.hi < from)..];
    out.clear();
    out.reserve(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if j == b.len() || (i < a.len() && a[i].lo < b[j].0) {
            out.push(a[i]);
            i += 1;
        } else {
            let (lo, hi) = b[j];
            out.push(Piece { lo, hi, vid, end });
            j += 1;
        }
    }
}

/// Calls `hit` on each piece that shares a half-slot with `mine`, in
/// order, until it answers true; answers whether one did.
pub(crate) fn meet(
    pieces: &[Piece],
    mine: &[(u32, u32)],
    mut hit: impl FnMut(&Piece) -> bool,
) -> bool {
    let (Some(p0), Some(&(m0, _))) = (pieces.first(), mine.first()) else {
        return false;
    };
    let mut i = pieces.partition_point(|p| p.hi < m0);
    let mut j = mine.partition_point(|&(_, hi)| hi < p0.lo);
    while i < pieces.len() && j < mine.len() {
        let p = &pieces[i];
        if p.hi < mine[j].0 {
            i += 1;
        } else if mine[j].1 < p.lo {
            j += 1;
        } else if hit(p) {
            return true;
        } else {
            i += 1;
        }
    }
    false
}

impl Sweep<'_> {
    /// The slots of `mask` the active set holds, in the order it first
    /// names them: `keys[..n]`, each `index << 6 | slot` with `index`
    /// the first entry of `active` that holds it.
    pub(crate) fn by_first(&self, mask: u64) -> ([u32; 64], usize) {
        let (mut keys, mut n, mut seen) = ([0u32; 64], 0, 0u64);
        for (i, &(_, _, r)) in self.active.iter().enumerate() {
            if seen == mask {
                break;
            }
            let k = slot(r).expect("an active value holds a register");
            if mask & !seen & (1 << k) != 0 {
                seen |= 1 << k;
                keys[n] = (i as u32) << 6 | k as u32;
                n += 1;
            }
        }
        (keys, n)
    }

    /// Add holder `vid`'s ranges to the union of slot `k`, which is valid.
    pub(crate) fn join_union(&mut self, k: usize, vid: u32, end: u32) {
        let mine = self.ranges.of(vid);
        merge(
            &self.unions[k],
            self.at,
            mine,
            vid,
            end,
            &mut self.union_buf,
        );
        std::mem::swap(&mut self.unions[k], &mut self.union_buf);
    }

    /// Make the union of slot `k` valid, from its holders' ranges.
    pub(crate) fn build_union(&mut self, k: usize) {
        if self.union_ok & (1 << k) != 0 {
            return;
        }
        let (mut u, mut buf) = (
            std::mem::take(&mut self.unions[k]),
            std::mem::take(&mut self.union_buf),
        );
        u.clear();
        for &(v, it, r) in &self.active {
            if slot(r) == Some(k) {
                merge(&u, self.at, self.ranges.of(v), v, it.end, &mut buf);
                std::mem::swap(&mut u, &mut buf);
            }
        }
        (self.unions[k], self.union_buf) = (u, buf);
        self.union_ok |= 1 << k;
    }

    /// The holders of slot `k` that have to leave it for an arrival live
    /// on `mine`, with their interval ends, into `out` (cleared first):
    /// those it meets somewhere, and those saved around calls (the
    /// reload after a call would land on the arrival). With sharing off
    /// every holder leaves.
    pub(crate) fn leavers(&mut self, k: usize, mine: &[(u32, u32)], out: &mut Vec<(u32, u32)>) {
        out.clear();
        if !self.share || self.saved_holders[k] > 0 {
            for &(v, it, r) in &self.active {
                if slot(r) == Some(k) && (!self.share || self.saved.contains(&v)) {
                    out.push((v, it.end));
                }
            }
        }
        if !self.share || mine.is_empty() {
            return;
        }
        self.build_union(k);
        meet(&self.unions[k], mine, |p| {
            if !out.iter().any(|&(v, _)| v == p.vid) {
                out.push((p.vid, p.end));
            }
            false
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Piece, meet, merge};

    fn met(pieces: &[Piece], mine: &[(u32, u32)]) -> Vec<u32> {
        let mut out = Vec::new();
        meet(pieces, mine, |p| {
            out.push(p.vid);
            false
        });
        out
    }

    #[test]
    fn merging_drops_what_ended_and_keeps_starts_in_order() {
        let mut u = Vec::new();
        merge(&[], 0, &[(0, 3), (10, 11)], 1, 5, &mut u);
        let mut v = Vec::new();
        merge(&u, 4, &[(6, 8), (12, 15)], 2, 7, &mut v);
        let got: Vec<(u32, u32, u32)> = v.iter().map(|p| (p.lo, p.hi, p.vid)).collect();
        assert_eq!(got, [(6, 8, 2), (10, 11, 1), (12, 15, 2)]);
    }

    #[test]
    fn meeting_names_each_holder_live_where_the_arrival_is() {
        let mut u = Vec::new();
        merge(&[], 0, &[(0, 1), (8, 9)], 1, 4, &mut u);
        let mut v = Vec::new();
        merge(&u, 0, &[(4, 5), (12, 13)], 2, 6, &mut v);
        // ranges meet only where they share a half-slot, not where they touch
        assert_eq!(met(&v, &[(2, 3)]), Vec::<u32>::new());
        assert_eq!(met(&v, &[(5, 8)]), [2, 1]);
        assert_eq!(met(&v, &[(9, 9), (13, 20)]), [1, 2]);
        assert!(meet(&v, &[(0, 0)], |p| p.vid == 1));
        assert!(!meet(&v, &[(0, 0)], |p| p.vid == 2));
    }
}
