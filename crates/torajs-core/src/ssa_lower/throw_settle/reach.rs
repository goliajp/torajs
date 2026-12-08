//! T, the functions that may hand a throw back to their caller, read off
//! the lowered bodies, and the pending checks it keeps.
//!
//! A user function is in T when, with every pending check read as a
//! plain jump to its clear side, its entry reaches a `ThrowSignal`
//! block; when the prediction holds it by its own or its original name;
//! when it forwards a call of a function in T, or a call whose callee is
//! unknown; and every `__vd_` declaration and unit function called is.
//! A function entering T keeps every pending check that names it, and a
//! kept check's throw side is walked in turn. Each block is walked once.

use std::collections::{HashMap, HashSet};
use std::fmt;

use super::Inputs;
use super::dump::{Out, fn_name};
use crate::ssa::{Callee, FuncId, InstKind, Module, TAIL_COPY_PREFIX, Terminator, ThrowLedger};

/// Why a function is in T.
#[derive(Clone, Copy)]
enum Reason {
    Predicted,
    SelfReach,
    Kept(FuncId),
    Forward(FuncId),
    ForwardUnknown,
    VdDecl,
    Unit,
}

struct Shown<'m>(&'m Module, Reason);

impl fmt::Display for Shown<'_> {
    fn fmt(&self, w: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.1 {
            Reason::Predicted => write!(w, "predicted"),
            Reason::SelfReach => write!(w, "self-reach"),
            Reason::Kept(g) => write!(w, "kept-check\t{}", fn_name(self.0, g)),
            Reason::Forward(g) => write!(w, "forwards\t{}", fn_name(self.0, g)),
            Reason::ForwardUnknown => write!(w, "forwards-unknown"),
            Reason::VdDecl => write!(w, "vd-decl"),
            Reason::Unit => write!(w, "unit"),
        }
    }
}

/// A name with its clone marks taken off: a tail-call copy's prefix,
/// and everything from the first `$$` on.
pub(super) fn original(name: &str) -> &str {
    let n = name.strip_prefix(TAIL_COPY_PREFIX).unwrap_or(name);
    n.split_once("$$").map_or(n, |(b, _)| b)
}

/// The bodies a callee names.
fn fids(c: &Callee) -> &[FuncId] {
    match c {
        Callee::Fn(f) => std::slice::from_ref(f),
        Callee::Slot(l) => l,
        Callee::Unknown => &[],
    }
}

struct Walk<'a> {
    module: &'a Module,
    ledgers: &'a [Option<Box<ThrowLedger>>],
    eligible: Vec<bool>,
    in_t: Vec<bool>,
    /// per function, the `at` block of each pending check whose shape
    /// held, to the check
    pend_at: Vec<HashMap<u32, usize>>,
    visited: Vec<Vec<bool>>,
    at_seen: Vec<Vec<bool>>,
    kept: Vec<Vec<bool>>,
    queue: Vec<FuncId>,
}

impl Walk<'_> {
    fn add_t(&mut self, f: FuncId, why: Reason, out: &mut Out) {
        let i = f.0 as usize;
        if self.in_t[i] {
            return;
        }
        self.in_t[i] = true;
        out.line("T", &[&fn_name(self.module, f), &Shown(self.module, why)]);
        self.queue.push(f);
    }

    fn walk(&mut self, i: usize, from: u32, why: Reason, out: &mut Out) {
        let (module, ledgers) = (self.module, self.ledgers);
        let mut stack = vec![from];
        while let Some(b) = stack.pop() {
            let seen = &mut self.visited[i][b as usize];
            if *seen {
                continue;
            }
            *seen = true;
            let block = &module.funcs[i].blocks[b as usize];
            let signal = block
                .insts
                .iter()
                .any(|x| matches!(x.kind, InstKind::ThrowSignal));
            if signal && self.eligible[i] {
                self.add_t(FuncId(i as u32), why, out);
            }
            if let Some(&ci) = self.pend_at[i].get(&b) {
                self.at_seen[i][ci] = true;
                let c = &ledgers[i].as_ref().expect("a pending check").checks[ci];
                stack.push(c.on_clear.0);
                if self.kept[i][ci] {
                    stack.push(c.on_throw.0);
                }
                continue;
            }
            match &block.term {
                Terminator::Br(t) => stack.push(t.0),
                Terminator::CondBr {
                    then_blk, else_blk, ..
                } => stack.extend([then_blk.0, else_blk.0]),
                Terminator::Ret(_) | Terminator::Unreachable => {}
            }
        }
    }
}

/// The pending checks T keeps, per function and check.
pub(super) fn run(
    module: &Module,
    ledgers: &[Option<Box<ThrowLedger>>],
    shape: &[Vec<bool>],
    inputs: &Inputs<'_>,
    out: &mut Out,
) -> Vec<Vec<bool>> {
    let n = module.funcs.len();
    let resume: HashSet<u32> = module.suspend_fns.iter().map(|s| s.resume.0).collect();
    let checks = |i: usize| ledgers[i].as_ref().map_or(0, |l| l.checks.len());
    let mut w = Walk {
        module,
        ledgers,
        eligible: (0..n)
            .map(|i| module.funcs[i].origin.is_user() && !resume.contains(&(i as u32)))
            .collect(),
        in_t: vec![false; n],
        pend_at: vec![HashMap::new(); n],
        visited: (module.funcs.iter())
            .map(|f| vec![false; f.blocks.len()])
            .collect(),
        at_seen: (0..n).map(|i| vec![false; checks(i)]).collect(),
        kept: (0..n).map(|i| vec![false; checks(i)]).collect(),
        queue: Vec::new(),
    };
    let mut callers_of: HashMap<u32, Vec<(usize, usize)>> = HashMap::new();
    let mut forwarders_of: HashMap<u32, Vec<usize>> = HashMap::new();
    let mut named: HashSet<FuncId> = HashSet::new();
    for (i, l) in ledgers.iter().enumerate() {
        let Some(l) = l else { continue };
        for (ci, c) in l.checks.iter().enumerate() {
            named.extend(c.callees.iter().flat_map(|c| fids(c).iter().copied()));
            if c.always {
                continue;
            }
            if shape[i][ci] {
                w.pend_at[i].insert(c.at.0, ci);
            }
            for g in c.callees.iter().flat_map(fids) {
                callers_of.entry(g.0).or_default().push((i, ci));
            }
        }
        for (c, _) in &l.forwarded {
            for g in fids(c) {
                forwarders_of.entry(g.0).or_default().push(i);
            }
        }
        let calls = l.forwarded.iter().chain(&l.taken).map(|e| &e.0);
        named.extend(calls.flat_map(|c| fids(c).iter().copied()));
        named.extend(l.declared.iter().chain(&l.via_kernel).map(|e| e.0));
    }
    seed(&mut w, &named, inputs, out);
    for i in 0..n {
        if !module.funcs[i].blocks.is_empty() {
            w.walk(i, 0, Reason::SelfReach, out);
        }
    }
    while let Some(g) = w.queue.pop() {
        for &(i, ci) in callers_of.get(&g.0).map_or(&[][..], Vec::as_slice) {
            if w.kept[i][ci] {
                continue;
            }
            w.kept[i][ci] = true;
            let caller = &module.funcs[i].name;
            out.line("kept-pair", &[&caller.as_str(), &ci, &fn_name(module, g)]);
            if w.at_seen[i][ci] {
                let c = &ledgers[i].as_ref().expect("a pending check").checks[ci];
                w.walk(i, c.on_throw.0, Reason::Kept(g), out);
            }
        }
        for &i in forwarders_of.get(&g.0).map_or(&[][..], Vec::as_slice) {
            if w.eligible[i] {
                w.add_t(FuncId(i as u32), Reason::Forward(g), out);
            }
        }
    }
    out.step("in-t", w.in_t.iter().filter(|t| **t).count() as u64);
    w.kept
}

/// T₀ before any walk: the prediction, the forwards of unknown callees,
/// and the callees with no body.
fn seed(w: &mut Walk<'_>, named: &HashSet<FuncId>, inputs: &Inputs<'_>, out: &mut Out) {
    let module = w.module;
    let mut table_names: Vec<Vec<&str>> = vec![Vec::new(); module.funcs.len()];
    for (name, f) in inputs.fn_table.iter() {
        table_names[f.0 as usize].push(name);
    }
    let holds = |n: &str| inputs.predicted.holds(n) || inputs.predicted.holds(original(n));
    for (i, f) in module.funcs.iter().enumerate() {
        if !w.eligible[i] || f.blocks.is_empty() {
            continue;
        }
        let own = std::iter::once(f.name.as_str()).chain(table_names[i].iter().copied());
        if own.into_iter().any(holds) {
            w.add_t(FuncId(i as u32), Reason::Predicted, out);
        }
    }
    for (i, l) in w.ledgers.iter().enumerate() {
        let unknown = l
            .as_ref()
            .is_some_and(|l| (l.forwarded.iter()).any(|(c, _)| matches!(c, Callee::Unknown)));
        if unknown && w.eligible[i] {
            w.add_t(FuncId(i as u32), Reason::ForwardUnknown, out);
        }
    }
    let mut named: Vec<FuncId> = named.iter().copied().collect();
    named.sort_unstable_by_key(|g| g.0);
    for g in named {
        let f = &module.funcs[g.0 as usize];
        if f.origin.is_kernel() || f.origin.is_rt_body() {
            continue;
        }
        if f.origin.is_vd_decl() {
            w.add_t(g, Reason::VdDecl, out);
        } else if module.unit_code.contains(&g) {
            w.add_t(g, Reason::Unit, out);
        } else if f.blocks.is_empty() {
            out.issue("no-body-callee", &[&f.name.as_str()]);
        }
    }
}
