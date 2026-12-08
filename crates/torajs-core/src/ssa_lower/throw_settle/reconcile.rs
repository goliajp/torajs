//! The ledgers against the bodies, before anything is rewritten. Each
//! class of call is checked on its own, so no shortfall in one class is
//! hidden by a surplus in another:
//!
//! - R1: a body's direct calls of each user function or `__vd_`
//!   declaration, against the calls its ledger declared;
//! - R2: a body's indirect calls by tag, against the ledger;
//! - R3: every declared call has one destination: a check, a forward
//!   or a taker;
//! - R4: a runtime body calls only kernels, runtime bodies and the
//!   runtime machinery's indirect functions.

use super::dump::{Out, callee, fn_name};
use crate::ssa::throw_ledger::bump;
use crate::ssa::{Callee, FuncId, Function, InstKind, Module, ThrowLedger};

pub(super) fn run(module: &Module, ledgers: &[Option<Box<ThrowLedger>>], out: &mut Out) {
    for (i, f) in module.funcs.iter().enumerate() {
        let l = ledgers[i].as_deref();
        if f.origin.is_rt_body() {
            rt_body(module, f, out);
        }
        if f.origin.is_user() && !f.blocks.is_empty() {
            calls(module, f, l, out);
        }
        if let Some(l) = l {
            destinations(module, f, l, out);
        }
    }
}

fn user_side(module: &Module, g: FuncId) -> bool {
    let o = module.funcs[g.0 as usize].origin;
    o.is_user() || o.is_vd_decl()
}

fn mismatch(
    out: &mut Out,
    kind: &'static str,
    f: &Function,
    class: &str,
    who: &str,
    n: (u32, u32),
) {
    if n.0 != n.1 {
        let (a, b) = n;
        out.issue(kind, &[&f.name.as_str(), &class, &who, &a, &b]);
    }
}

/// R1 and R2: the calls the body holds, then the ledger's count.
fn calls(module: &Module, f: &Function, l: Option<&ThrowLedger>, out: &mut Out) {
    let mut direct: Vec<(FuncId, u32)> = Vec::new();
    let (mut user, mut rt, mut post) = (0u32, 0u32, 0u32);
    for inst in f.blocks.iter().flat_map(|b| b.insts.iter()) {
        match &inst.kind {
            InstKind::Call(t, _) if user_side(module, t.fid()) => bump(&mut direct, t.fid(), 1),
            InstKind::CallIndirect(tag, ..) if tag.is_user() => user += 1,
            InstKind::CallIndirect(tag, ..) if tag.is_rt() => rt += 1,
            InstKind::CallIndirect(..) => post += 1,
            _ => {}
        }
    }
    let empty = ThrowLedger::default();
    let l = l.unwrap_or(&empty);
    let declared: Vec<(FuncId, u32)> = (l.declared.iter())
        .filter(|(g, _)| user_side(module, *g))
        .copied()
        .collect();
    let count = |v: &[(FuncId, u32)], g: FuncId| v.iter().find(|(k, _)| *k == g).map_or(0, |e| e.1);
    let mut keys: Vec<FuncId> = direct.iter().chain(&declared).map(|e| e.0).collect();
    keys.sort_unstable_by_key(|g| g.0);
    keys.dedup();
    for g in keys {
        let n = (count(&direct, g), count(&declared, g));
        mismatch(out, "R1", f, "direct", fn_name(module, g), n);
    }
    let slots: u32 = l.declared_slot.iter().map(|e| e.1).sum();
    let user_n = (user, slots + l.declared_unknown);
    mismatch(out, "R2", f, "user-indirect", "-", user_n);
    mismatch(
        out,
        "R2",
        f,
        "rt-indirect",
        "-",
        (rt, l.declared_rt_indirect),
    );
    mismatch(out, "R2", f, "post-settle-indirect", "-", (post, 0));
}

/// R3: what the checks, forwards and takers account for, then what the
/// ledger declared.
fn destinations(module: &Module, f: &Function, l: &ThrowLedger, out: &mut Out) {
    let mut direct: Vec<(FuncId, u32)> = Vec::new();
    let mut slot: Vec<(Vec<FuncId>, u32)> = Vec::new();
    let mut unknown = 0u32;
    let mut kernel: Vec<(FuncId, u32)> = Vec::new();
    for c in &l.checks {
        for (g, n) in &c.covers_direct {
            bump(&mut direct, *g, *n);
        }
        for (s, n) in &c.covers_slot {
            bump(&mut slot, s.clone(), *n);
        }
        unknown += c.covers_unknown;
        for (g, n) in &c.covers_kernel {
            bump(&mut kernel, *g, *n);
        }
    }
    for (c, n) in l.forwarded.iter().chain(&l.taken) {
        match c {
            Callee::Fn(g) => bump(&mut direct, *g, *n),
            Callee::Slot(s) => bump(&mut slot, s.clone(), *n),
            Callee::Unknown => unknown += n,
        }
    }
    let find = |v: &[(FuncId, u32)], g: FuncId| v.iter().find(|e| e.0 == g).map_or(0, |e| e.1);
    let mut keys: Vec<FuncId> = direct.iter().chain(&l.declared).map(|e| e.0).collect();
    keys.sort_unstable_by_key(|g| g.0);
    keys.dedup();
    for g in keys {
        let n = (find(&direct, g), find(&l.declared, g));
        mismatch(out, "R3", f, "direct", fn_name(module, g), n);
    }
    let sfind =
        |v: &[(Vec<FuncId>, u32)], k: &Vec<FuncId>| v.iter().find(|e| &e.0 == k).map_or(0, |e| e.1);
    let mut skeys: Vec<&Vec<FuncId>> = slot.iter().chain(&l.declared_slot).map(|e| &e.0).collect();
    skeys.sort_by_key(|k| k.iter().map(|f| f.0).collect::<Vec<_>>());
    skeys.dedup();
    for k in skeys {
        let n = (sfind(&slot, k), sfind(&l.declared_slot, k));
        let who = callee(module, &Callee::Slot(k.clone()));
        mismatch(out, "R3", f, "slot", &who, n);
    }
    mismatch(out, "R3", f, "unknown", "?", (unknown, l.declared_unknown));
    let mut kkeys: Vec<FuncId> = kernel.iter().chain(&l.via_kernel).map(|e| e.0).collect();
    kkeys.sort_unstable_by_key(|g| g.0);
    kkeys.dedup();
    for g in kkeys {
        let n = (find(&kernel, g), find(&l.via_kernel, g));
        mismatch(out, "R3", f, "via-kernel", fn_name(module, g), n);
    }
}

/// R4: one line per call a runtime body must not make.
fn rt_body(module: &Module, f: &Function, out: &mut Out) {
    for inst in f.blocks.iter().flat_map(|b| b.insts.iter()) {
        let bad = match &inst.kind {
            InstKind::Call(t, _) => {
                let o = module.funcs[t.fid().0 as usize].origin;
                (!o.is_kernel() && !o.is_rt_body()).then(|| fn_name(module, t.fid()).to_string())
            }
            InstKind::CallIndirect(tag, ..) => (!tag.is_rt()).then(|| "indirect".to_string()),
            _ => None,
        };
        if let Some(who) = bad {
            out.issue("R4", &[&f.name.as_str(), &"rt-body-call", &who, &1, &0]);
        }
    }
}

/// R4 for a runtime body built after the settling: its offending calls.
pub(crate) fn rt_body_strays(module: &Module, f: &Function) -> usize {
    let mut out = Out::new(0, false);
    rt_body(module, f, &mut out);
    out.issues.values().sum::<u64>() as usize
}
