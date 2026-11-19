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
//! nowhere but by calls applying it down to a non-function result, or,
//! for a return slot, one call short of that. The annotations the pass
//! aligns are the only ones those values meet in the first case. In
//! the second, `mix(b)()` hands out the innermost function, and once
//! every closure the slot holds answers a cell, that call is keyed
//! ([`applied_key`]) so each place the value lands reads it as a cell:
//! a call argument marks its parameter, an unannotated binding joins
//! the closure-holding names, and an annotated one takes the repr the
//! call returns. A read that hands out the `() => F` value itself
//! (into a binding, field, element or parameter typed by its own
//! annotation) would meet a bare-lane spelling there, so such a slot
//! keeps the reprs it has. Both arms then answer cells, `mix(false)()`
//! included: with the two kept apart, the value one call hands out
//! would be a cell or a bare pointer depending on the arm, and no one
//! spelling reads both. A function-typed slot that never holds a
//! function returning a closure is untouched, so `xs.map(cb)` and
//! every number-returning callback keep their direct lane.
//!
//! Every slot is found by name. A name some parameter, local binding
//! or nested declaration also binds may reach that binding instead of
//! the top-level function, so such a name keys no call and hands no
//! const or parameter the closures of the function's slot.

mod ann;
mod flow;
mod spell;

use std::collections::{HashMap, HashSet};

use super::push_child_stmts;
use crate::ast::type_ann::{fnsig::fn_type_ann, kw};
use crate::ast::{Ast, Expr, ExprId, Stmt};
use ann::{align_ret, depth, nested, split};
use flow::{Flow, body_consts, read_only_at};
use spell::{spellings, write_back};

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
    /// the functions whose `f()()` a call site may key: no other
    /// binding shares the name
    keyed: HashSet<String>,
}

impl NestedRets {
    pub(crate) fn collect(ast: &Ast, fn_returns: &HashMap<String, Vec<ExprId>>) -> Self {
        let mut rets: HashMap<String, Option<String>> = HashMap::new();
        let mut slots: Vec<Delivery> = Vec::new();
        let mut via_call: Vec<(ExprId, String)> = Vec::new();
        let lifted = |e: ExprId| lifted_name(ast, e);
        let flow = Flow::collect(ast);
        let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
        while let Some(s) = stack.pop() {
            match s {
                Stmt::FnDecl {
                    name,
                    return_type,
                    params,
                    ..
                } => {
                    rets.insert(name.clone(), return_type.clone());
                    slots.extend(ret_slot(ast, &flow, fn_returns, s));
                    // a member call hands arguments the by-name calls miss
                    let by_name = !member_entry(name) && flow.top_level(name);
                    for (i, p) in params.iter().enumerate().filter(|_| by_name) {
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
                } if nested(ann) => match lifted(*init) {
                    Some(l) => slots.push(Delivery {
                        slot: Slot::Let(*init),
                        lits: vec![l],
                        closed: flow.only_called(name, depth(ann)),
                    }),
                    None => via_call.extend(callee_fn(ast, &flow, *init).map(|f| (*init, f))),
                },
                _ => {}
            }
            push_child_stmts(s, &mut stack);
        }
        // a const a call initializes holds what that call's return slot
        // holds; it never drives the marking, the return slot does
        let via: Vec<Delivery> = (via_call.into_iter())
            .filter_map(|(init, f)| {
                let ret = Slot::Ret(f);
                let held = slots.iter().find(|d| d.slot == ret)?;
                let lits = held.lits.clone();
                Some(Delivery {
                    slot: Slot::Let(init),
                    lits,
                    closed: false,
                })
            })
            .collect();
        slots.extend(via);
        slots.retain(|d| !d.lits.is_empty() && d.lits.iter().all(|l| rets.contains_key(l)));
        let keyed = (slots.iter())
            .filter_map(|d| match &d.slot {
                Slot::Ret(f) if flow.top_level(f) => Some(f.clone()),
                _ => None,
            })
            .collect();
        NestedRets { slots, rets, keyed }
    }

    /// One round of the marking fixpoint: the closures delivered into
    /// one closed slot answer in one repr. True when it marked one.
    pub(crate) fn round(&self, ret_marked: &mut HashSet<String>) -> bool {
        let mut changed = false;
        // every closure a return slot holds answers a cell, so a call
        // of what the function returns hands one back
        for d in &self.slots {
            if let Slot::Ret(f) = &d.slot
                && self.keyed.contains(f)
                && d.lits.iter().all(|l| ret_marked.contains(l))
            {
                changed |= ret_marked.insert(applied_key(f));
            }
        }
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
                    None if ret_marked.contains(l) => {
                        align_ret(now, &fn_type_ann("__cls", "", kw::ANY))
                    }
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

/// The return slot of the function `s` declares, when its declared
/// return is a nested fn type and every return site delivers a closure
/// literal (or a top-level const of its body holding one).
fn ret_slot(
    ast: &Ast,
    flow: &Flow,
    fn_returns: &HashMap<String, Vec<ExprId>>,
    s: &Stmt,
) -> Option<Delivery> {
    let Stmt::FnDecl {
        name,
        return_type,
        params,
        body,
        ..
    } = s
    else {
        return None;
    };
    let ann = return_type.as_deref().filter(|a| nested(a))?;
    let sites = fn_returns.get(name)?;
    let held = body_consts(params, body, |e| lifted_name(ast, e));
    // a held const read anywhere but at a return site hands its
    // closure elsewhere too
    let delivered = |e: &ExprId| match ast.get_expr(*e) {
        Expr::Ident(n) => (held.get(n).cloned()).filter(|_| read_only_at(ast, body, n, sites)),
        _ => lifted_name(ast, *e),
    };
    Some(Delivery {
        slot: Slot::Ret(name.clone()),
        lits: sites.iter().map(delivered).collect::<Option<_>>()?,
        closed: flow.uses_seen(ast, name) && flow.ret_closed(name, 1 + depth(ann)),
    })
}

/// The ret-marked key of `f()()`: a call of what `f` returns hands back
/// a closure cell. No function is named this, so it marks no return.
pub(crate) fn applied_key(f: &str) -> String {
    format!("{f}()")
}

/// The top-level function `e` calls by name.
fn callee_fn(ast: &Ast, flow: &Flow, e: ExprId) -> Option<String> {
    match ast.get_expr(e) {
        Expr::Call { callee, .. } => match ast.get_expr(*callee) {
            Expr::Ident(f) if flow.top_level(f) => Some(f.clone()),
            _ => None,
        },
        _ => None,
    }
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

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_applied;
