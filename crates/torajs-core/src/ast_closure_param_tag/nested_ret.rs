//! The return lane one level down: a function type whose RETURN is a
//! function type, filled by a closure literal (`function mk(): () => F
//! { return () => f }`, `const mk: () => F = () => f`).
//!
//! The outer lane already agrees with the value: a ret-marked function
//! answers a closure cell and its annotation says `__cls(`. The inner
//! one did not. The lifted closure `() => f` is ret-marked on its own
//! (it returns a closure), so its entry answers a closure cell, while
//! the annotation its callers read the call's type from — `mk`'s return
//! annotation, or the binding's — still spelled that return `__fn(`.
//! `mk()()` then took the closure cell as a bare code address and
//! jumped into its header (exit 138).
//!
//! Only these slots change, and only where every value they can hold
//! is a closure literal whose entry this pass sees: the return of a
//! function all of whose return sites are closure literals (or a
//! top-level `const` of its body holding one and read only there), a
//! `const` initialized by one, and a parameter, never rebound, of a
//! function named nowhere but as the callee of calls that each hand
//! one. A slot's return spelling takes the repr its closures' returns
//! carry, at every depth, only when they all carry the same one.
//!
//! When they differ (`if (b) return () => f; return () => inc`), the
//! slot's closures are ret-marked together — the plain one then hands
//! back `inc` through its forwarder — but only when the slot is read
//! nowhere but by calls applying it down to a non-function result. The
//! annotations the pass aligns are the only ones those values meet
//! then; a value that escapes into a binding, field, element or
//! parameter typed by its own annotation would meet a bare-lane
//! spelling there, so such a slot keeps the reprs it has. A
//! function-typed slot that never holds a function returning a closure
//! is untouched, so `xs.map(cb)` and every number-returning callback
//! keep their direct lane.

mod flow;

use std::collections::{HashMap, HashSet};

use super::push_child_stmts;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::ast_closure_param_tag_retag::push_child_stmts_mut;
use crate::type_ann_fnsig::{close_paren, fn_type_ann, ret_of_tail};
use flow::{Flow, body_consts, read_only_at};

/// A slot a closure literal is delivered into.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Slot {
    /// the return of the named function
    Ret(String),
    /// the `const` whose initializer is this expression
    Let(ExprId),
    /// a parameter of the named function, by position
    Param(String, usize),
}

struct Delivery {
    slot: Slot,
    /// the lifted functions of the closure literals the slot holds
    lits: Vec<String>,
    /// every read of the slot applies it down to a non-function result
    closed: bool,
}

/// Every slot whose values are all closure literals, with the lifted
/// functions of those literals.
pub(crate) struct NestedRets {
    slots: Vec<Delivery>,
    /// the declared return of every function, `None` when unannotated
    rets: HashMap<String, Option<String>>,
}

impl NestedRets {
    pub(crate) fn collect(ast: &Ast, fn_returns: &HashMap<String, Vec<ExprId>>) -> Self {
        let mut rets: HashMap<String, Option<String>> = HashMap::new();
        let mut slots: Vec<Delivery> = Vec::new();
        let lifted = |e: ExprId| lifted_name(ast, e);
        let flow = Flow::collect(ast);
        let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
        while let Some(s) = stack.pop() {
            match s {
                Stmt::FnDecl {
                    name,
                    return_type,
                    params,
                    body,
                    ..
                } => {
                    rets.insert(name.clone(), return_type.clone());
                    if let Some(ann) = return_type.as_deref().filter(|a| nested(a))
                        && let Some(sites) = fn_returns.get(name)
                    {
                        let held = body_consts(params, body, lifted);
                        // a held const read anywhere but at a return
                        // site hands its closure elsewhere too
                        let delivered = |e: &ExprId| match ast.get_expr(*e) {
                            Expr::Ident(n) => held
                                .get(n)
                                .cloned()
                                .filter(|_| read_only_at(ast, body, n, sites)),
                            _ => lifted(*e),
                        };
                        if let Some(lits) = sites.iter().map(delivered).collect() {
                            slots.push(Delivery {
                                slot: Slot::Ret(name.clone()),
                                lits,
                                closed: !member_entry(name)
                                    && flow.ret_closed(name, 1 + depth(ann)),
                            });
                        }
                    }
                    // a member call hands arguments the by-name calls miss
                    for (i, p) in params.iter().enumerate().filter(|_| !member_entry(name)) {
                        if let Some(ann) = p.type_ann.as_deref().filter(|a| nested(a))
                            && flow.fixed_param(&p.name)
                            && let Some(lits) = args(ast, &flow, name, i)
                        {
                            slots.push(Delivery {
                                slot: Slot::Param(name.clone(), i),
                                lits,
                                closed: flow.only_called(&p.name, depth(ann)),
                            });
                        }
                    }
                }
                Stmt::LetDecl {
                    mutable: false,
                    name,
                    type_ann: Some(ann),
                    init,
                    ..
                } if nested(ann) => {
                    if let Some(l) = lifted(*init) {
                        slots.push(Delivery {
                            slot: Slot::Let(*init),
                            lits: vec![l],
                            closed: flow.only_called(name, depth(ann)),
                        });
                    }
                }
                _ => {}
            }
            push_child_stmts(s, &mut stack);
        }
        slots.retain(|d| !d.lits.is_empty() && d.lits.iter().all(|l| rets.contains_key(l)));
        NestedRets { slots, rets }
    }

    /// One round of the marking fixpoint: the closures delivered into
    /// one closed slot answer in one repr. True when it marked one.
    pub(crate) fn round(&self, ret_marked: &mut HashSet<String>) -> bool {
        let mut changed = false;
        for d in self.slots.iter().filter(|d| d.closed) {
            // an unannotated one answers whatever it returns
            let fn_typed: Vec<&String> = d
                .lits
                .iter()
                .filter(|l| self.rets[*l].as_deref().is_none_or(|r| split(r).is_some()))
                .collect();
            if fn_typed.iter().any(|l| ret_marked.contains(*l)) {
                for l in fn_typed {
                    changed |= ret_marked.insert(l.clone());
                }
            }
        }
        changed
    }

    /// After the retag: each slot's return spelling takes the repr of
    /// the returns of the closures delivered into it, when they agree.
    /// A closure's own return may be such a slot, so this runs to a
    /// fixpoint over an index of the current spellings; it only ever
    /// turns `__fn(` into `__cls(`, so it ends.
    pub(crate) fn align(&self, ast: &mut Ast, ret_marked: &HashSet<String>) {
        if self.slots.is_empty() {
            return;
        }
        let (mut rets, mut cur) = spellings(&ast.stmts, &self.slots);
        let mut written: HashMap<Slot, String> = HashMap::new();
        loop {
            let mut want: Vec<(&Slot, String)> = Vec::new();
            for d in &self.slots {
                let Some(now) = cur.get(&d.slot) else {
                    continue;
                };
                let mut each = d.lits.iter().map(|l| match rets.get(l) {
                    Some(lr) => align_ret(now, lr),
                    // unannotated yet, its return inferred later from
                    // the returns: a ret-marked one answers a closure
                    None if ret_marked.contains(l) => align_ret(now, "__cls()->(any)"),
                    None => now.clone(),
                });
                let Some(next) = each.next() else { continue };
                if next != *now && each.all(|n| n == next) {
                    want.push((&d.slot, next));
                }
            }
            if want.is_empty() {
                break;
            }
            for (slot, next) in want {
                if let Slot::Ret(m) = slot {
                    rets.insert(m.clone(), next.clone());
                }
                cur.insert(slot.clone(), next.clone());
                written.insert(slot.clone(), next);
            }
        }
        if !written.is_empty() {
            write_back(&mut ast.stmts, &written);
        }
    }
}

/// A class method or a dispatch entry. `super.m()` calls it by name,
/// but a member call the class desugar leaves for lowering (`x.m()`
/// where an unrelated class declares `m` too) reaches it unseen, so
/// its by-name calls are not all of its uses.
fn member_entry(f: &str) -> bool {
    crate::check_method_name::is_class_method_name(f)
}

fn lifted_name(ast: &Ast, e: ExprId) -> Option<String> {
    match ast.get_expr(e) {
        Expr::Closure { fn_name, .. } => Some(fn_name.clone()),
        _ => None,
    }
}

/// The closure literals handed to parameter `i` of `f`, when `f` is
/// read nowhere but as the callee of calls that each hand one.
fn args(ast: &Ast, flow: &Flow, f: &str, i: usize) -> Option<Vec<String>> {
    flow.calls_of(f)?
        .iter()
        .map(|c| match ast.get_expr(*c) {
            Expr::Call { args, .. } => lifted_name(ast, *args.get(i)?),
            _ => None,
        })
        .collect()
}

/// One walk: the declared return of every function, and the current
/// spelling of every slot.
fn spellings(
    stmts: &[Stmt],
    slots: &[Delivery],
) -> (HashMap<String, String>, HashMap<Slot, String>) {
    let wanted: HashSet<&Slot> = slots.iter().map(|d| &d.slot).collect();
    let mut rets = HashMap::new();
    let mut cur = HashMap::new();
    let mut stack: Vec<&Stmt> = stmts.iter().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::FnDecl {
                name,
                return_type,
                params,
                ..
            } => {
                if let Some(ann) = return_type {
                    rets.insert(name.clone(), ann.clone());
                    let slot = Slot::Ret(name.clone());
                    if wanted.contains(&slot) {
                        cur.insert(slot, ann.clone());
                    }
                }
                for (i, p) in params.iter().enumerate() {
                    let slot = Slot::Param(name.clone(), i);
                    if let Some(ann) = &p.type_ann
                        && wanted.contains(&slot)
                    {
                        cur.insert(slot, ann.clone());
                    }
                }
            }
            Stmt::LetDecl {
                type_ann: Some(ann),
                init,
                ..
            } if wanted.contains(&Slot::Let(*init)) => {
                cur.insert(Slot::Let(*init), ann.clone());
            }
            _ => {}
        }
        push_child_stmts(s, &mut stack);
    }
    (rets, cur)
}

fn write_back(stmts: &mut [Stmt], want: &HashMap<Slot, String>) {
    let mut stack: Vec<&mut Stmt> = stmts.iter_mut().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::FnDecl {
                name,
                return_type,
                params,
                ..
            } => {
                if let Some(a) = want.get(&Slot::Ret(name.clone())) {
                    *return_type = Some(a.clone());
                }
                for (i, p) in params.iter_mut().enumerate() {
                    if let Some(a) = want.get(&Slot::Param(name.clone(), i)) {
                        p.type_ann = Some(a.clone());
                    }
                }
            }
            Stmt::LetDecl { type_ann, init, .. } => {
                if let Some(a) = want.get(&Slot::Let(*init)) {
                    *type_ann = Some(a.clone());
                }
            }
            _ => {}
        }
        push_child_stmts_mut(s, &mut stack);
    }
}

/// A fn-type annotation taken apart: `(nullable, marker, params, ret)`.
/// Only the two plain-call markers answer; `__mth(` and the rest keep
/// their own lanes.
fn split(ann: &str) -> Option<(bool, &str, &str, &str)> {
    let (nullable, inner) = match ann.strip_prefix("__nullable(") {
        Some(rest) => (true, rest.strip_suffix(')')?),
        None => (false, ann),
    };
    let marker = ["__fn", "__cls"]
        .into_iter()
        .find(|m| inner.starts_with(m) && inner[m.len()..].starts_with('('))?;
    let after = &inner[marker.len() + 1..];
    let cp = close_paren(after)?;
    let ret = ret_of_tail(&after[cp + 1..])?;
    Some((nullable, marker, &after[..cp], ret))
}

/// A fn type whose return is a fn type: the only slots whose return
/// has a repr to agree on.
fn nested(ann: &str) -> bool {
    split(ann).is_some_and(|(_, _, _, r)| split(r).is_some())
}

/// How many function levels `ann` nests: `() => (x: number) => number`
/// is two, a call through each reaching a non-function value.
fn depth(ann: &str) -> usize {
    split(ann).map_or(0, |(_, _, _, r)| 1 + depth(r))
}

fn join(nullable: bool, marker: &str, params: &str, ret: &str) -> String {
    let f = fn_type_ann(marker, params, ret);
    if nullable {
        format!("__nullable({f})")
    } else {
        f
    }
}

/// `a` with the closure repr of `l` at its own level and every return
/// level below.
fn align(a: &str, l: &str) -> String {
    match (split(a), split(l)) {
        (Some((n, am, ap, ar)), Some((_, lm, _, lr))) => {
            let marker = if lm == "__cls" { "__cls" } else { am };
            join(n, marker, ap, &align(ar, lr))
        }
        _ => a.to_string(),
    }
}

/// `slot`'s return aligned with `l_ret`, the declared return of a
/// closure delivered into the slot.
fn align_ret(slot: &str, l_ret: &str) -> String {
    match split(slot) {
        Some((n, m, p, r)) => join(n, m, p, &align(r, l_ret)),
        None => slot.to_string(),
    }
}

#[cfg(test)]
mod tests;
