//! Mutable Linear-Scan sweep state — the four-way free pool
//! (caller / callee × GPR / FPR) and its allocation / expiry
//! machinery; eviction is in `linear_scan_spill`. Split out of
//! `linear_scan.rs` when stack-argument support pushed the file past
//! the 500-line prod limit; `allocate_linear_scan` stays there
//! and drives this.

use std::collections::VecDeque;
use std::marker::PhantomData;
use torajs_core::ssa::id_hash::{HashMap, HashSet};

use crate::isa::Isa;
use crate::linear_scan_calls::CallCosts;
use crate::linear_scan_holders::Piece;
use crate::live_ranges::LazyRanges;
use crate::liveness::Interval;
use crate::reg::{Fpr, Gpr, Reg};
use crate::value_map::ValueMap;

/// Mutable Linear-Scan sweep state. The free pool is split four ways
/// (caller / callee × GPR / FPR) so a call-crossing value can be
/// restricted to callee-saved registers — the ones the calling
/// convention guarantees survive a call. Caller-saved registers are handed only
/// to values that never outlive a call.
pub(crate) struct Sweep<'a, I> {
    /// Final ValueId → register map being built.
    pub(crate) by_value: ValueMap<Reg>,
    /// (ValueId, interval, reg) of every live value that HOLDS a pool
    /// register; two values hold one register when neither is live
    /// where the other is (`share`). Its order breaks ties between
    /// registers (`by_first`), so entries leave by swap-remove only. A
    /// spilled value never enters (`activate`) and a victim leaves as
    /// it spills: it holds no register — keeping it would make the
    /// sweep O(live values), which a 65k-element array literal (every
    /// element live to the final stores) turned quadratic (555-01).
    pub(crate) active: Vec<(u32, Interval, Reg)>,
    /// Per register (`slot`): how many entries of `active` hold it, how
    /// many of those are saved around calls, and, once a share has
    /// asked, their live ranges from `at` on, each naming its holder (holders
    /// that expired end before it, so they are left in): `unions[k]`
    /// holds one while bit `k` of `union_ok` is set. A union that
    /// lapses keeps its buffer for the next.
    pub(crate) holders: [u8; 64],
    pub(crate) saved_holders: [u8; 64],
    pub(crate) unions: Vec<Vec<Piece>>,
    pub(crate) union_ok: u64,
    /// The buffer a union is rebuilt into before it swaps in.
    pub(crate) union_buf: Vec<Piece>,
    /// The buffer the holders leaving a register are listed in.
    pub(crate) leaver_buf: Vec<(u32, u32)>,
    /// Half-slot where the value being placed starts: no later arrival
    /// is live before it.
    pub(crate) at: u32,
    /// Where each value is live inside its interval (`live_ranges`).
    pub(crate) ranges: &'a LazyRanges<'a>,
    pub(crate) free_caller_gpr: VecDeque<Gpr>,
    pub(crate) free_callee_gpr: VecDeque<Gpr>,
    pub(crate) free_caller_fpr: VecDeque<Fpr>,
    pub(crate) free_callee_fpr: VecDeque<Fpr>,
    /// sp-relative offset of the next spill slot (grows by 8; all
    /// spilled values are 64-bit GPR or D-form FPR).
    pub(crate) next_spill_offset: u32,
    /// `Gpr::number` / `Fpr::number` bitmasks of the callee-saved registers
    /// actually handed out — the frame saves/restores exactly these.
    pub(crate) used_callee_gpr_mask: u32,
    pub(crate) used_callee_fpr_mask: u32,
    /// Frequency-aware spill weights
    /// (`spill_weight::compute_spill_weights`). The victim scan
    /// prefers the LOWEST weight so a loop-carried hot value never
    /// loses its register to a cold prelude ref with a merely-longer
    /// interval.
    pub(crate) weights: HashMap<u32, u64>,
    /// Call-crossing values handed a caller-saved register because the
    /// callee-saved pool was full; each is saved around the calls it
    /// crosses (`linear_scan_calls::collect_call_saves`).
    pub(crate) caller_crossing: Vec<u32>,
    /// The values of `caller_crossing`, for lookup.
    pub(crate) saved: HashSet<u32>,
    pub(crate) call_costs: CallCosts,
    /// Values that must keep a register: a spill slot holds 8 bytes,
    /// a vector 16. Never chosen as a victim; an arrival among them
    /// always takes one, and is saved whole around the calls it
    /// crosses.
    pub(crate) unspillable: HashSet<u32>,
    /// Frame offset of each alloca result. A spilled alloca lives in
    /// its own slot: its address is recomputed from SP, never stored.
    pub(crate) alloca_slots: HashMap<u32, u32>,
    /// Whether a value may take a register another holds where the
    /// two are never both live; `TORAJS_SHARE_OFF=1` turns it off
    /// (bisect gate).
    pub(crate) share: bool,
    /// Whether a call-crossing value may take a caller-saved register
    /// saved around its calls; `TORAJS_CALL_SAVE_OFF=1` turns it off
    /// (bisect gate).
    pub(crate) save_calls: bool,
    /// `TORAJS_REGALLOC_DUMP`: narrate evictions and shares to stderr.
    pub(crate) log: bool,
    /// A value whose definition costs a move unless it lands where
    /// another one is, keyed to that one (`linear_scan_alloc`).
    pub(crate) hints: HashMap<u32, u32>,
    isa: PhantomData<I>,
}

/// Most values that hold one register at a time: finding a register to
/// share scans the holders, so an unbounded chain would make the sweep
/// quadratic in the values a long function keeps in holes.
pub(crate) const MAX_HOLDERS: u8 = 32;

/// `holders` index of a pool register.
pub(crate) fn slot(reg: Reg) -> Option<usize> {
    match reg {
        Reg::Gpr(g) => Some(g.number() as usize),
        Reg::Fpr(f) => Some(32 + f.number() as usize),
        Reg::SpillGpr(_) | Reg::SpillFpr(_) => None,
    }
}

fn pool<R: Copy>(regs: &[R], n: usize) -> VecDeque<R> {
    regs.iter().take(n).copied().collect()
}

impl<'a, I: Isa> Sweep<'a, I> {
    /// `TORAJS_REGALLOC_POOL=<n>` keeps the first `n` registers of each
    /// of the four pools, so that sharing and spilling run everywhere
    /// (a test surface for both).
    pub(crate) fn new(
        spill_base: u32,
        weights: HashMap<u32, u64>,
        call_costs: CallCosts,
        ranges: &'a LazyRanges<'a>,
        reserved: &[Gpr],
    ) -> Self {
        let switches = crate::switches::get();
        let n = switches.pool;
        Sweep {
            by_value: ValueMap::with_ids(0),
            active: Vec::new(),
            holders: [0; 64],
            saved_holders: [0; 64],
            unions: vec![Vec::new(); 64],
            union_ok: 0,
            union_buf: Vec::new(),
            leaver_buf: Vec::new(),
            at: 0,
            ranges,
            free_caller_gpr: pool(I::CALLER_SAVED_SCRATCH, n),
            free_callee_gpr: pool(I::CALLEE_SAVED_SCRATCH, n)
                .into_iter()
                .filter(|g| !reserved.contains(g))
                .collect(),
            free_caller_fpr: pool(I::FP_CALLER_SAVED_SCRATCH, n),
            free_callee_fpr: pool(I::FP_CALLEE_SAVED_SCRATCH, n),
            next_spill_offset: spill_base,
            used_callee_gpr_mask: 0,
            used_callee_fpr_mask: 0,
            weights,
            hints: HashMap::default(),
            caller_crossing: Vec::new(),
            saved: HashSet::default(),
            call_costs,
            unspillable: HashSet::default(),
            alloca_slots: HashMap::default(),
            share: !switches.share_off,
            save_calls: !switches.call_save_off,
            log: false,
            isa: PhantomData,
        }
    }

    /// Record a live value's home; only a pool register joins the
    /// active set (doc on `active`).
    pub(crate) fn activate(&mut self, vid: u32, interval: Interval, reg: Reg) {
        let Some(k) = slot(reg) else { return };
        self.active.push((vid, interval, reg));
        self.holders[k] += 1;
        self.saved_holders[k] += u8::from(self.saved.contains(&vid));
        if self.union_ok & (1 << k) != 0 {
            self.join_union(k, vid, interval.end);
        }
    }

    /// Drop `active[i]`; answers whether it was its register's last
    /// holder. A holder that leaves before it expires takes its ranges
    /// out of the union only through `forget_union`.
    pub(crate) fn deactivate(&mut self, i: usize) -> bool {
        let (vid, _, reg) = self.active.swap_remove(i);
        let k = slot(reg).expect("an active value holds a register");
        self.holders[k] -= 1;
        self.saved_holders[k] -= u8::from(self.saved.contains(&vid));
        if self.holders[k] == 0 {
            self.union_ok &= !(1 << k);
        }
        self.holders[k] == 0
    }

    /// Save a call-crossing value in a caller-saved register around the
    /// calls it crosses (`linear_scan_calls::collect_call_saves`).
    pub(crate) fn save_around_calls(&mut self, vid: u32) {
        self.caller_crossing.push(vid);
        self.saved.insert(vid);
    }

    /// Release every active interval whose end is strictly before
    /// `cur_start`; its register returns to the pool it came from once
    /// no other holder of it is active.
    pub(crate) fn expire(&mut self, cur_start: u32) {
        self.at = 2 * cur_start;
        let mut i = 0;
        while i < self.active.len() {
            if self.active[i].1.end < cur_start {
                let reg = self.active[i].2;
                if self.deactivate(i) {
                    self.release(reg);
                }
            } else {
                i += 1;
            }
        }
    }

    /// Return a freed register to its originating pool (LIFO — keeps
    /// register pressure tight). Spilled slots release nothing (their
    /// stack offset is owned for the whole function lifetime).
    pub(crate) fn release(&mut self, reg: Reg) {
        match reg {
            Reg::Gpr(g) => {
                if I::CALLER_SAVED_SCRATCH.contains(&g) {
                    self.free_caller_gpr.push_front(g);
                } else if I::CALLEE_SAVED_SCRATCH.contains(&g) {
                    self.free_callee_gpr.push_front(g);
                }
            }
            Reg::Fpr(f) => {
                if I::FP_CALLER_SAVED_SCRATCH.contains(&f) {
                    self.free_caller_fpr.push_front(f);
                } else if I::FP_CALLEE_SAVED_SCRATCH.contains(&f) {
                    self.free_callee_fpr.push_front(f);
                }
            }
            Reg::SpillGpr(_) | Reg::SpillFpr(_) => {}
        }
    }

    /// Take `reg` out of the free pool for a value that must sit in
    /// that exact register (a parameter kept in its argument lane).
    /// `false` when `reg` is not a pool register.
    // left to the inliner it stays out of line once it covers both classes
    #[inline(always)]
    pub(crate) fn claim(&mut self, reg: Reg) -> bool {
        match reg {
            Reg::Gpr(g) => {
                let before = self.free_caller_gpr.len();
                self.free_caller_gpr.retain(|&f| f != g);
                self.free_caller_gpr.len() < before
            }
            // no floating-point lane is a pool register: nothing to take
            Reg::Fpr(_) if !I::FP_ARG_IN_POOL => false,
            Reg::Fpr(f) => {
                let before = self.free_caller_fpr.len();
                self.free_caller_fpr.retain(|&r| r != f);
                self.free_caller_fpr.len() < before
            }
            Reg::SpillGpr(_) | Reg::SpillFpr(_) => false,
        }
    }

    /// Pop a callee-saved GPR and record it in the used-mask.
    pub(crate) fn take_callee_gpr(&mut self) -> Option<Gpr> {
        let g = self.free_callee_gpr.pop_front()?;
        self.used_callee_gpr_mask |= 1 << g.number();
        Some(g)
    }

    /// Pop a callee-saved FPR and record it in the used-mask.
    pub(crate) fn take_callee_fpr(&mut self) -> Option<Fpr> {
        let f = self.free_callee_fpr.pop_front()?;
        self.used_callee_fpr_mask |= 1 << f.number();
        Some(f)
    }

    pub(crate) fn alloc_spill_slot(&mut self) -> u32 {
        let off = self.next_spill_offset;
        self.next_spill_offset += 8;
        off
    }

    /// The slot spilled `vid` lives in: an alloca's own, or a new one.
    pub(crate) fn spill_home(&mut self, vid: u32) -> u32 {
        match self.alloca_slots.get(&vid) {
            Some(&slot) => slot,
            None => self.alloc_spill_slot(),
        }
    }
}
