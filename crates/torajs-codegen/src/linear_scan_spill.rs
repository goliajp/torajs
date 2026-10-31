//! Spilling and sharing at the sweep's active set: when no register of
//! the asked pool is free, the arrival takes one whose holders are all
//! dead wherever it is live, or the holders it would meet go to stack
//! slots, or the arrival does.

use crate::isa::Isa;
use crate::linear_scan_holders::{clear_mask, meet, pool_mask};
use crate::linear_scan_sweep::{MAX_HOLDERS, Sweep, slot};
use crate::liveness::Interval;
use crate::reg::Reg;

/// Whether `reg` is in the asked pool: the arrival's register class,
/// callee-saved or caller-saved.
fn in_pool<I: Isa>(reg: Reg, is_fp: bool, callee: bool) -> bool {
    slot(reg).is_some_and(|k| pool_mask::<I>(is_fp, callee) & (1 << k) != 0)
}

impl<I: Isa> Sweep<'_, I> {
    /// A register of the asked pool (callee-saved or caller-saved, of
    /// the arrival's class) every holder of which is dead wherever `vid`
    /// is live, the first such in the order the active set first names
    /// them: the arrival takes it without evicting anyone. A holder
    /// saved around the calls it crosses keeps its register to itself,
    /// since the reload after a call would land on the arrival; a
    /// register with `MAX_HOLDERS` holders takes no more.
    pub(crate) fn share(&mut self, vid: u32, is_fp: bool, callee: bool) -> Option<Reg> {
        if !self.share {
            return None;
        }
        let mine = self.ranges.of(vid);
        if mine.is_empty() {
            return None;
        }
        // the pool's registers by first holder, until one fits
        let mut todo = pool_mask::<I>(is_fp, callee);
        let mut i = 0;
        while todo != 0 && i < self.active.len() {
            let reg = self.active[i].2;
            let k = slot(reg).expect("a pool register");
            i += 1;
            if todo & (1 << k) == 0 {
                continue;
            }
            todo &= !(1 << k);
            if self.sharable(vid, reg) {
                return Some(reg);
            }
        }
        None
    }

    /// Whether `vid` may take `reg`, a register the active set holds,
    /// beside its holders: none is live where `vid` is, none is saved
    /// around calls, and it has room for one more.
    pub(crate) fn sharable(&mut self, vid: u32, reg: Reg) -> bool {
        let Some(k) = slot(reg) else {
            return false;
        };
        if self.holders[k] == 0 || self.holders[k] >= MAX_HOLDERS || self.saved_holders[k] > 0 {
            return false;
        }
        self.build_union(k);
        let mine = self.ranges.of(vid);
        let free = !mine.is_empty() && !meet(&self.unions[k], mine, |_| true);
        if free && self.log {
            eprintln!("  share %{vid} -> {reg:?}");
        }
        free
    }

    /// The register of the value `vid` is hinted to, when `vid` may
    /// share it: a callee-saved one when `vid` crosses a call.
    pub(crate) fn hinted(&mut self, vid: u32, is_fp: bool, crossing: bool) -> Option<Reg> {
        if !self.share {
            return None;
        }
        let reg = *self.by_value.get(self.hints.get(&vid)?)?;
        if !(in_pool::<I>(reg, is_fp, true) || !crossing && in_pool::<I>(reg, is_fp, false)) {
            return None;
        }
        // the hinted value died where `vid` starts: its register is free
        if let Reg::Gpr(g) = reg
            && self.free_callee_gpr.contains(&g)
        {
            self.free_callee_gpr.retain(|&f| f != g);
            self.used_callee_gpr_mask |= 1 << g.number();
            return Some(reg);
        }
        if self.claim(reg) || self.sharable(vid, reg) {
            return Some(reg);
        }
        None
    }

    /// Poletto & Sarkar 1999 "spill at active" over registers with
    /// several holders: a register of the matching class (callee-saved
    /// only when `callee_only`, i.e. the new arrival crosses a call)
    /// frees up when every holder the arrival would meet spills; the
    /// holders dead on all of its ranges stay and share it. The cheapest
    /// register to clear is the one whose leaving holders weigh least
    /// (frequency-aware spill weights), the furthest end breaking ties;
    /// the arrival spills instead when it weighs less than them, or the
    /// same with the shorter remaining range.
    ///
    /// Returns the reg to assign to the new arrival; the holders that
    /// leave have their `by_value` rewritten to a spill slot each and
    /// drop out of `active`; the register is already in the used-mask
    /// if it was callee-saved.
    pub(crate) fn spill_at_active(
        &mut self,
        new_vid: u32,
        new_interval: Interval,
        is_fp: bool,
        callee_only: bool,
    ) -> Reg {
        let mine = match self.share {
            true => self.ranges.of(new_vid),
            false => &[],
        };
        let best = self.cheapest_clear(mine, is_fp, callee_only);
        let new_weight = self.weights.get(&new_vid).copied().unwrap_or(0);
        let pinned = self.unspillable.contains(&new_vid);
        assert!(
            !pinned || best.is_some(),
            "no register to evict for unspillable value %{new_vid}"
        );
        let spill = |off: u32| match is_fp {
            true => Reg::SpillFpr(off),
            false => Reg::SpillGpr(off),
        };
        match best {
            Some((reg, cost, end))
                if pinned
                    || cost < new_weight
                    || (cost == new_weight && end > new_interval.end as i64) =>
            {
                let k = slot(reg).expect("a pool register");
                let mut out = std::mem::take(&mut self.leaver_buf);
                self.leavers(k, mine, &mut out);
                let mut i = 0;
                while i < self.active.len() {
                    let (vid, _, r) = self.active[i];
                    if r != reg || !out.iter().any(|&(v, _)| v == vid) {
                        i += 1;
                        continue;
                    }
                    if self.log {
                        eprintln!("  evict %{vid} {reg:?} for %{new_vid}");
                    }
                    let off = self.spill_home(vid);
                    self.by_value.insert(vid, spill(off));
                    self.deactivate(i);
                }
                self.leaver_buf = out;
                // the union still holds the leavers' ranges
                self.union_ok &= !(1 << k);
                reg
            }
            _ => {
                if self.log {
                    eprintln!("  spill %{new_vid} (best {best:?})");
                }
                spill(self.spill_home(new_vid))
            }
        }
    }

    /// The register of the asked class and pool that is cheapest to
    /// clear for an arrival live on `mine`, with the summed weight of
    /// the holders that would leave it and the furthest end among them;
    /// registers tie in the order the active set first names them.
    /// `None` when no register of the pool is held. A register one of
    /// whose leavers may not spill, or that would keep `MAX_HOLDERS`
    /// holders besides the arrival, is never chosen.
    pub(crate) fn cheapest_clear(
        &mut self,
        mine: &[(u32, u32)],
        is_fp: bool,
        callee_only: bool,
    ) -> Option<(Reg, u64, i64)> {
        let (keys, n) = self.by_first(clear_mask::<I>(is_fp, callee_only));
        let mut out = std::mem::take(&mut self.leaver_buf);
        let mut best: Option<(Reg, u64, i64)> = None;
        for &key in &keys[..n] {
            let (k, reg) = ((key & 63) as usize, self.active[(key >> 6) as usize].2);
            self.leavers(k, mine, &mut out);
            // summed leaver weight, furthest leaver end, and whether a
            // leaver may not spill
            let (mut cost, mut end, mut pinned) = (0u64, -1i64, false);
            for &(v, e) in &out {
                cost = cost.saturating_add(self.weights.get(&v).copied().unwrap_or(0));
                end = end.max(e as i64);
                pinned |= self.unspillable.contains(&v);
            }
            if pinned || self.holders[k] - out.len() as u8 >= MAX_HOLDERS {
                continue;
            }
            if best.is_none_or(|(_, c, e)| cost < c || (cost == c && end > e)) {
                best = Some((reg, cost, end));
            }
        }
        self.leaver_buf = out;
        best
    }
}
