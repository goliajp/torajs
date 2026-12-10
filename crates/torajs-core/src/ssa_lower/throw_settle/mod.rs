//! Settling the throw checks that wait after user calls
//! (`TORAJS_THROW_SETTLE=1` or `2`), once every body is lowered and before the
//! call holds are settled. Off, no body has a ledger and nothing here
//! runs.
//!
//! In order: the ledgers are reconciled against the bodies
//! ([`reconcile`]); each pending check's block is checked to still end
//! in its probe; T, the functions that may hand a throw back to their
//! caller, is read off the bodies and closed over the kept checks and
//! the forwards ([`reach`]); the checks T did not keep are folded away,
//! leaving their blocks as if never emitted ([`rewrite`]), and the call
//! holds of those bodies renumbered ([`holds`]). Findings are printed,
//! and with `2` they are an internal error; a hold piece the rewrite
//! left in a state no rule covers is one either way.

mod dump;
mod holds;
mod reach;
pub(crate) mod reconcile;
mod rewrite;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use dump::{Out, callees};

use crate::ssa::throw_ledger::{self, ThrowCheck};
use crate::ssa::{FnTable, GlobalTarget, InstKind, Module, RuntimeStatic, ThrowLedger};
use crate::ssa_lower::throw_calls::Predicted;
use crate::ssa_lower_intrinsics_obj_capture::TAG_GATE_MARK_SYM;

/// What the settling reads besides the module.
pub(crate) struct Inputs<'a> {
    pub(crate) predicted: &'a Predicted,
    pub(crate) fn_table: &'a FnTable,
    /// the clones the checker pointed calls at
    pub(crate) retargets: &'a HashMap<crate::ast::ExprId, String>,
}

/// What the settling changed that other passes count.
#[derive(Default)]
pub(crate) struct Settled {
    /// findings that broke an invariant
    pub(crate) issues: u64,
    /// the stand-in tag tests the removed throw sides held
    pub(crate) stand_ins: usize,
}

pub(crate) fn settle(module: &mut Module, inputs: Inputs<'_>) -> Settled {
    let dump_on = throw_ledger::dumping();
    if !throw_ledger::settling() {
        // off, the dump only counts what the default build emits
        if dump_on {
            let out = Out::new(throw_ledger::next_round(), true);
            let n = probes(module);
            out.line("probes", &[&n, &n]);
            out.line("catch-typed", &[&throw_ledger::take_catch_typed()]);
        }
        return Settled::default();
    }
    let mut out = Out::new(throw_ledger::next_round(), dump_on);
    let ledgers: Vec<Option<Box<ThrowLedger>>> = (module.funcs.iter_mut())
        .map(|f| f.throw_ledger.take())
        .collect();
    reconcile::run(module, &ledgers, &mut out);
    let shape = rewrite::shapes(module, &ledgers);
    let kept = reach::run(module, &ledgers, &shape, &inputs, &mut out);
    let before = probes(module);
    let mark = inputs.fn_table.kernel(TAG_GATE_MARK_SYM);
    let stand_ins = rewrite::run(module, &ledgers, (&shape, &kept), mark, &mut out);
    let after = probes(module);
    checks(module, &ledgers, (&shape, &kept), &mut out);
    out.line("probes", &[&before, &after]);
    names(module, &inputs, &out);
    out.line("catch-typed", &[&throw_ledger::take_catch_typed()]);
    out.step("stand-ins-removed", stand_ins as u64);
    out.finish();
    let issues = out.issues.values().sum();
    assert!(
        issues == 0 || !throw_ledger::strict(),
        "settling the throw checks found {issues} mismatches: {:?}",
        out.issues
    );
    Settled { issues, stand_ins }
}

/// The reads of the in-flight flag in the module.
fn probes(module: &Module) -> usize {
    let insts = module
        .funcs
        .iter()
        .flat_map(|f| f.blocks.iter())
        .flat_map(|b| &b.insts);
    let is_probe = |k: &InstKind| {
        matches!(
            k,
            InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::ThrowActive))
        )
    };
    insts.filter(|i| is_probe(&i.kind)).count()
}

fn verdict(c: &ThrowCheck, shape: bool, kept: bool) -> &'static str {
    match (c.always, shape, kept) {
        (true, ..) => "always",
        (false, false, _) => "shape-bad",
        (false, true, true) => "kept",
        (false, true, false) => "dropped",
    }
}

/// One line per check, and the totals.
fn checks(
    module: &Module,
    ledgers: &[Option<Box<ThrowLedger>>],
    (shape, kept): (&[Vec<bool>], &[Vec<bool>]),
    out: &mut Out,
) {
    let mut t: HashMap<&'static str, u64> = HashMap::new();
    let mut count = |k: &'static str, n: u64| *t.entry(k).or_default() += n;
    for (i, l) in ledgers.iter().enumerate() {
        let Some(l) = l else { continue };
        let caller = module.funcs[i].name.as_str();
        let (direct, slot) = (total(&l.declared), total(&l.declared_slot));
        let (fw, tk) = (total(&l.forwarded), total(&l.taken));
        let unknown = l.declared_unknown;
        out.line("ledger", &[&caller, &direct, &slot, &unknown, &fw, &tk]);
        for (ci, c) in l.checks.iter().enumerate() {
            let v = verdict(c, shape[i][ci], kept[i][ci]);
            let via = !c.covers_kernel.is_empty();
            let who = callees(module, &c.callees);
            let site = format!("{}:{}", c.site.file(), c.site.line());
            let (today, always, via) = (u8::from(c.today), u8::from(c.always), u8::from(via));
            let unresolved = u8::from(c.unresolved);
            let at = (c.at.0, c.on_throw.0, c.on_clear.0);
            out.line(
                "check",
                &[
                    &caller,
                    &ci,
                    &at.0,
                    &at.1,
                    &at.2,
                    &today,
                    &always,
                    &via,
                    &v,
                    &unresolved,
                ],
            );
            out.line(
                "check-detail",
                &[&caller, &ci, &who, &c.asks, &site, &c.probes],
            );
            count(v, 1);
            if v == "shape-bad" {
                out.issue("shape-bad", &[&caller, &at.0, &site]);
            }
            if c.always && c.callees.is_empty() {
                count("kernel-always", 1);
            }
            if c.unresolved {
                count("unresolved-always", 1);
                count(
                    if c.today {
                        "unresolved-today1"
                    } else {
                        "unresolved-today0"
                    },
                    1,
                );
            }
            if !c.always {
                count("pending", 1);
                count(
                    if c.today {
                        "pending-today1"
                    } else {
                        "pending-today0"
                    },
                    1,
                );
                if !c.today {
                    count("pending-today0-probes", u64::from(c.probes));
                }
            }
            if v == "dropped" {
                count("dropped-probes", u64::from(c.probes));
                if c.today {
                    out.issue(
                        "today-kept-settle-dropped",
                        &[&caller, &at.0, &c.asks, &who, &site],
                    );
                }
            }
        }
    }
    let mut t: Vec<_> = t.into_iter().collect();
    t.sort();
    for (k, n) in t {
        out.line("total", &[&k, &n]);
    }
}

fn total<T>(v: &[(T, u32)]) -> u32 {
    v.iter().map(|e| e.1).sum()
}

/// The names that resolve to no body: the prediction's, the slots'
/// dropped ones, and the clones calls were pointed at.
fn names(module: &Module, inputs: &Inputs<'_>, out: &Out) {
    let mut known: HashSet<&str> = module.funcs.iter().map(|f| f.name.as_str()).collect();
    known.extend(inputs.fn_table.keys());
    let originals: HashSet<&str> = known.iter().map(|n| reach::original(n)).collect();
    let mut pred: Vec<&String> = (inputs.predicted.names())
        .filter(|n| !known.contains(n.as_str()) && !originals.contains(n.as_str()))
        .collect();
    pred.sort();
    for n in pred {
        out.line("unresolved-predicted", &[n]);
    }
    for n in throw_ledger::take_sync_bodies() {
        out.line("sync-body", &[&n]);
    }
    let mut drops = throw_ledger::take_slot_drops();
    drops.sort();
    drops.dedup();
    for n in drops {
        let held = u8::from(inputs.predicted.holds(&n));
        out.line("slot-drop", &[&n, &held]);
    }
    let mut clones: Vec<&String> = (inputs.retargets.values())
        .filter(|n| !known.contains(n.as_str()))
        .collect();
    clones.sort();
    clones.dedup();
    for n in clones {
        let held = u8::from(inputs.predicted.holds(n));
        out.line("unresolved-retarget", &[n, &held]);
    }
}
