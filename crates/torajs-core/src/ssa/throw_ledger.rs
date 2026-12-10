//! What a function body records about the user calls it emits and the
//! throw checks that wait on them, until the checks are settled once
//! every body is lowered. Recorded only while settling is switched on
//! (`TORAJS_THROW_SETTLE=1`, or `2`, which also turns each mismatch the
//! settling finds into an internal error); off, every body's ledger
//! stays `None`.

use std::cell::{Cell, RefCell};
use std::panic::Location;

use super::{BlockId, Callee, FuncId, Function, GlobalTarget, InstKind, RuntimeStatic};

/// A function body's calls of the user's side and where each went.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThrowLedger {
    /// direct calls, per callee
    pub declared: Vec<(FuncId, u32)>,
    /// user indirect calls whose callee list is known, by the sorted list
    pub declared_slot: Vec<(Vec<FuncId>, u32)>,
    /// user indirect calls whose callee list is unknown
    pub declared_unknown: u32,
    /// indirect calls of the runtime machinery's own functions
    pub declared_rt_indirect: u32,
    /// user functions a runtime kernel called on the lane's behalf: no
    /// call instruction names them
    pub via_kernel: Vec<(FuncId, u32)>,
    /// calls whose pending throw goes back to this body's caller
    pub forwarded: Vec<(Callee, u32)>,
    /// calls whose pending throw a kernel takes, or the callee settles
    pub taken: Vec<(Callee, u32)>,
    pub checks: Vec<ThrowCheck>,
}

/// One throw check after a group of calls.
#[derive(Debug, Clone, PartialEq)]
pub struct ThrowCheck {
    /// ends in the check's `cond_br`
    pub at: BlockId,
    pub on_throw: BlockId,
    pub on_clear: BlockId,
    /// the blocks made while the check was emitted, `.0 .. .1`; all but
    /// `on_clear` are its throw side
    pub throw_side: (BlockId, BlockId),
    pub callees: Vec<Callee>,
    pub covers_direct: Vec<(FuncId, u32)>,
    pub covers_slot: Vec<(Vec<FuncId>, u32)>,
    pub covers_unknown: u32,
    pub covers_kernel: Vec<(FuncId, u32)>,
    /// stays whatever the settling finds
    pub always: bool,
    /// what the prediction answered for the group; recorded, not used
    pub today: bool,
    /// the prediction's questions, for the dump
    pub asks: String,
    /// the consuming entry's caller
    pub site: &'static Location<'static>,
    /// how many reads of the in-flight flag the check emitted
    pub probes: u32,
    /// asked for as pending, checked always: its slot list named a
    /// body the module does not have
    pub unresolved: bool,
}

/// How a check after a group of calls was asked for.
pub(crate) struct CheckKind {
    pub(crate) always: bool,
    pub(crate) today: bool,
    pub(crate) via_kernel: bool,
    pub(crate) unresolved: bool,
}

thread_local! {
    static SETTLE: Cell<bool> = const { Cell::new(false) };
    static DUMP: Cell<bool> = const { Cell::new(false) };
    static STRICT: Cell<bool> = const { Cell::new(false) };
    static ROUND: Cell<u32> = const { Cell::new(0) };
    static CATCH_TYPED: Cell<u32> = const { Cell::new(0) };
    static SLOT_DROPS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static SYNC_BODIES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Settling is switched on for the lowering in progress.
pub(crate) fn settling() -> bool {
    SETTLE.with(Cell::get)
}

/// `TORAJS_THROW_SETTLE`: 0 off, 1 on, 2 on with each finding an
/// internal error.
pub(crate) fn switch_from_env() -> u8 {
    match std::env::var_os("TORAJS_THROW_SETTLE") {
        Some(v) if v == "1" => 1,
        Some(v) if v == "2" => 2,
        _ => 0,
    }
}

/// A finding of the settling is an internal error.
pub(crate) fn strict() -> bool {
    STRICT.with(Cell::get)
}

/// The settling's dump is asked for.
pub(crate) fn dumping() -> bool {
    DUMP.with(Cell::get)
}

/// The switches for one `lower_inner`, read once; dropping it switches
/// both off, so nothing lowered later builds a ledger.
pub(crate) struct SettleScope(());

impl SettleScope {
    pub(crate) fn enter() -> SettleScope {
        let switch = switch_from_env();
        SETTLE.with(|c| c.set(switch > 0));
        STRICT.with(|c| c.set(switch == 2));
        DUMP.with(|c| {
            c.set(std::env::var_os("TORAJS_THROW_SETTLE_DUMP").is_some_and(|v| v == "1"))
        });
        SettleScope(())
    }
}

impl Drop for SettleScope {
    fn drop(&mut self) {
        SETTLE.with(|c| c.set(false));
        STRICT.with(|c| c.set(false));
        DUMP.with(|c| c.set(false));
    }
}

#[cfg(test)]
impl SettleScope {
    /// Settling on for a test, whatever the environment says.
    pub(crate) fn on() -> SettleScope {
        SETTLE.with(|c| c.set(true));
        SettleScope(())
    }
}

/// The next settling's number in this process, for the dump.
/// The round [`next_round`] last started.
pub(crate) fn round() -> u32 {
    ROUND.with(Cell::get)
}

pub(crate) fn next_round() -> u32 {
    ROUND.with(|c| {
        c.set(c.get() + 1);
        c.get()
    })
}

/// A catch parameter took the inferred type.
pub(crate) fn note_catch_typed() {
    CATCH_TYPED.with(|c| c.set(c.get() + 1));
}

/// The catch parameters typed since the last call.
pub(crate) fn take_catch_typed() -> u32 {
    CATCH_TYPED.with(|c| c.replace(0))
}

/// A name a slot's callee list dropped: the module has no body by it.
pub(crate) fn note_slot_drop(name: &str) {
    SLOT_DROPS.with(|v| v.borrow_mut().push(name.to_string()));
}

/// The names dropped since the last call.
pub(crate) fn take_slot_drops() -> Vec<String> {
    SLOT_DROPS.with(|v| std::mem::take(&mut *v.borrow_mut()))
}

/// An async body that never awaits, settled in place, while settling.
pub(crate) fn note_sync_body(name: &str) {
    if settling() {
        SYNC_BODIES.with(|v| v.borrow_mut().push(name.to_string()));
    }
}

/// The bodies noted since the last call.
pub(crate) fn take_sync_bodies() -> Vec<String> {
    SYNC_BODIES.with(|v| std::mem::take(&mut *v.borrow_mut()))
}

pub(crate) fn bump<K: PartialEq>(list: &mut Vec<(K, u32)>, key: K, n: u32) {
    match list.iter_mut().find(|(k, _)| *k == key) {
        Some((_, c)) => *c += n,
        None => list.push((key, n)),
    }
}

/// Moves one count of `from` to `to`; false when `list` has none.
fn move_one<K: PartialEq>(list: &mut Vec<(K, u32)>, from: &K, to: K) -> bool {
    let Some(i) = list.iter().position(|(k, c)| k == from && *c > 0) else {
        return false;
    };
    list[i].1 -= 1;
    if list[i].1 == 0 {
        list.remove(i);
    }
    bump(list, to, 1);
    true
}

/// A slot's callee list as a ledger key.
pub(crate) fn slot_key(list: &[FuncId]) -> Vec<FuncId> {
    let mut k = list.to_vec();
    k.sort_unstable_by_key(|f| f.0);
    k.dedup();
    k
}

/// A callee as a forwarded / taken key: a slot by its sorted list.
fn callee_key(c: Callee) -> Callee {
    match c {
        Callee::Slot(l) => Callee::Slot(slot_key(&l)),
        c => c,
    }
}

impl ThrowLedger {
    pub(crate) fn declare(&mut self, callee: &Callee) {
        match callee {
            Callee::Fn(f) => bump(&mut self.declared, *f, 1),
            Callee::Slot(l) => bump(&mut self.declared_slot, slot_key(l), 1),
            Callee::Unknown => self.declared_unknown += 1,
        }
    }

    pub(crate) fn forward(&mut self, callees: Vec<Callee>) {
        for c in callees {
            bump(&mut self.forwarded, callee_key(c), 1);
        }
    }

    pub(crate) fn take(&mut self, callees: Vec<Callee>) {
        for c in callees {
            bump(&mut self.taken, callee_key(c), 1);
        }
    }

    /// One direct call of `from` now calls `to`.
    pub(crate) fn retarget(&mut self, from: FuncId, to: FuncId) {
        move_one(&mut self.declared, &from, to);
        let (old, new) = (Callee::Fn(from), Callee::Fn(to));
        if move_one(&mut self.forwarded, &old, new.clone()) || move_one(&mut self.taken, &old, new)
        {
            return;
        }
        for c in &mut self.checks {
            if move_one(&mut c.covers_direct, &from, to) {
                for callee in &mut c.callees {
                    if *callee == Callee::Fn(from) {
                        *callee = Callee::Fn(to);
                        break;
                    }
                }
                return;
            }
        }
    }
}

impl ThrowCheck {
    fn cover(&mut self, c: &Callee, via_kernel: bool) {
        match c {
            Callee::Fn(f) if via_kernel => bump(&mut self.covers_kernel, *f, 1),
            Callee::Fn(f) => bump(&mut self.covers_direct, *f, 1),
            Callee::Slot(l) => bump(&mut self.covers_slot, slot_key(l), 1),
            Callee::Unknown => self.covers_unknown += 1,
        }
    }

    /// `b` is a block of the throw side.
    pub fn on_throw_side(&self, b: u32) -> bool {
        (self.throw_side.0.0..self.throw_side.1.0).contains(&b) && b != self.on_clear.0
    }
}

impl Function {
    /// The ledger, made on first use; `None` while settling is off.
    pub(crate) fn ledger_mut(&mut self) -> Option<&mut ThrowLedger> {
        if !settling() {
            return None;
        }
        Some(self.throw_ledger.get_or_insert_with(Default::default))
    }

    /// `b` is on the throw side of a check still waiting to be settled.
    pub(crate) fn pending_throw_side(&self, b: usize) -> bool {
        self.throw_ledger
            .as_ref()
            .is_some_and(|l| (l.checks.iter()).any(|c| !c.always && c.on_throw_side(b as u32)))
    }

    /// Records the check `emit` just made after the calls of `callees`:
    /// `at` was the current block, and the function had `before` blocks
    /// and `at` had `insts` instructions when it started.
    pub(crate) fn record_check(
        &mut self,
        (at, before, insts): (BlockId, usize, usize),
        callees: Vec<Callee>,
        asks: String,
        kind: CheckKind,
        site: &'static Location<'static>,
    ) {
        let (on_throw, on_clear) = match &self.blocks[at.0 as usize].term {
            super::Terminator::CondBr {
                then_blk, else_blk, ..
            } => (*then_blk, *else_blk),
            _ => (at, at),
        };
        let is_probe = |k: &InstKind| {
            matches!(
                k,
                InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::ThrowActive))
            )
        };
        let tail = self.blocks[at.0 as usize].insts[insts..].iter();
        let made = self.blocks[before..].iter().flat_map(|b| b.insts.iter());
        let probes = tail.chain(made).filter(|i| is_probe(&i.kind)).count() as u32;
        let end = BlockId(self.blocks.len() as u32);
        let mut check = ThrowCheck {
            at,
            on_throw,
            on_clear,
            throw_side: (BlockId(before as u32), end),
            callees: Vec::new(),
            covers_direct: Vec::new(),
            covers_slot: Vec::new(),
            covers_unknown: 0,
            covers_kernel: Vec::new(),
            always: kind.always,
            today: kind.today,
            asks,
            site,
            probes,
            unresolved: kind.unresolved,
        };
        for c in &callees {
            check.cover(c, kind.via_kernel);
        }
        check.callees = callees;
        let ledger = self
            .ledger_mut()
            .expect("a check is recorded while settling");
        if kind.via_kernel {
            for (f, n) in &check.covers_kernel {
                bump(&mut ledger.via_kernel, *f, *n);
            }
        }
        ledger.checks.push(check);
    }
}
