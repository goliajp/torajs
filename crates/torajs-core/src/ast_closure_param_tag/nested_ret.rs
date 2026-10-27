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
//! `const` of its own body holding one), a `const` initialized by one,
//! and a parameter of a function named nowhere but as the callee of
//! calls that each hand one. There the closures delivered into one
//! slot answer in one repr — one ret-marked makes all of them so, and
//! a named function one of them returns is wrapped in its forwarder by
//! the existing ret-marked wrap — and the slot's return spelling takes
//! the repr their annotations carry, at every depth. A slot that can
//! also hold another value keeps its spelling, and a function-typed
//! slot that never holds a function returning a closure is untouched,
//! so `xs.map(cb)` and every number-returning callback keep their
//! direct lane.

use std::collections::{HashMap, HashSet};

use super::push_child_stmts;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::ast_closure_param_tag_retag::push_child_stmts_mut;
use crate::type_ann_fnsig::{close_paren, fn_type_ann, ret_of_tail};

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

/// Every slot whose values are all closure literals, with the lifted
/// functions of those literals.
pub(crate) struct NestedRets {
    slots: Vec<(Slot, Vec<String>)>,
    /// the declared return of every function, `None` when unannotated
    rets: HashMap<String, Option<String>>,
}

impl NestedRets {
    pub(crate) fn collect(ast: &Ast, fn_returns: &HashMap<String, Vec<ExprId>>) -> Self {
        let mut rets: HashMap<String, Option<String>> = HashMap::new();
        let mut slots: Vec<(Slot, Vec<String>)> = Vec::new();
        let lifted = |e: ExprId| lifted_name(ast, e);
        // built on the first parameter that asks
        let mut callers: Option<Callers> = None;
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
                    if return_type.as_deref().is_some_and(nested)
                        && let Some(sites) = fn_returns.get(name)
                    {
                        let held = const_closures(ast, body);
                        let delivered = |e: &ExprId| match ast.get_expr(*e) {
                            Expr::Ident(n) => held.get(n).cloned(),
                            _ => lifted(*e),
                        };
                        if let Some(ls) = sites.iter().map(delivered).collect() {
                            slots.push((Slot::Ret(name.clone()), ls));
                        }
                    }
                    for (i, p) in params.iter().enumerate() {
                        if p.type_ann.as_deref().is_some_and(nested)
                            && let Some(ls) = callers
                                .get_or_insert_with(|| Callers::collect(ast))
                                .args(ast, name, i)
                        {
                            slots.push((Slot::Param(name.clone(), i), ls));
                        }
                    }
                }
                Stmt::LetDecl {
                    mutable: false,
                    type_ann: Some(ann),
                    init,
                    ..
                } if nested(ann) => {
                    if let Some(l) = lifted(*init) {
                        slots.push((Slot::Let(*init), vec![l]));
                    }
                }
                _ => {}
            }
            push_child_stmts(s, &mut stack);
        }
        slots.retain(|(_, ls)| !ls.is_empty() && ls.iter().all(|l| rets.contains_key(l)));
        NestedRets { slots, rets }
    }

    /// One round of the marking fixpoint: the closures delivered into
    /// one slot answer in one repr. True when it marked one.
    pub(crate) fn round(&self, ret_marked: &mut HashSet<String>) -> bool {
        let mut changed = false;
        for (_, ls) in &self.slots {
            // an unannotated one answers whatever it returns
            let fn_typed: Vec<&String> = ls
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
    /// the returns of the closures delivered into it. A closure's own
    /// return may be such a slot, so this runs to a fixpoint; it only
    /// ever turns `__fn(` into `__cls(`, so it ends.
    pub(crate) fn align(&self, ast: &mut Ast, ret_marked: &HashSet<String>) {
        if self.slots.is_empty() {
            return;
        }
        loop {
            let rets = current_rets(&ast.stmts);
            let mut want: HashMap<Slot, String> = HashMap::new();
            for (slot, ls) in &self.slots {
                let cur = match slot {
                    Slot::Ret(m) => rets.get(m).cloned(),
                    Slot::Let(init) => let_ann(&ast.stmts, *init),
                    Slot::Param(f, i) => param_ann(&ast.stmts, f, *i),
                };
                let Some(cur) = cur else { continue };
                let mut next = cur.clone();
                for l in ls {
                    match rets.get(l) {
                        Some(lr) => next = align_ret(&next, lr),
                        // unannotated yet, its return inferred later from
                        // the returns: a ret-marked one answers a closure
                        None if ret_marked.contains(l) => {
                            next = align_ret(&next, "__cls()->(any)");
                        }
                        None => {}
                    }
                }
                if next != cur {
                    want.insert(slot.clone(), next);
                }
            }
            if want.is_empty() {
                return;
            }
            write_back(&mut ast.stmts, &want);
        }
    }
}

fn lifted_name(ast: &Ast, e: ExprId) -> Option<String> {
    match ast.get_expr(e) {
        Expr::Closure { fn_name, .. } => Some(fn_name.clone()),
        _ => None,
    }
}

/// The `const`s of one body (not of a function nested in it) that a
/// closure literal initializes, by name; a name declared twice is left
/// out.
fn const_closures(ast: &Ast, body: &[Stmt]) -> HashMap<String, String> {
    let mut out: HashMap<String, Option<String>> = HashMap::new();
    let mut stack: Vec<&Stmt> = body.iter().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::FnDecl { .. } => continue,
            Stmt::LetDecl {
                name,
                mutable,
                init,
                ..
            } => {
                let l = lifted_name(ast, *init).filter(|_| !*mutable);
                out.entry(name.clone())
                    .and_modify(|v| *v = None)
                    .or_insert(l);
            }
            _ => {}
        }
        push_child_stmts(s, &mut stack);
    }
    out.into_iter().filter_map(|(n, l)| Some((n, l?))).collect()
}

/// The direct calls of every function named only as a callee: a name
/// read anywhere else may be called through an alias this pass does not
/// see, so its parameters keep their spelling.
struct Callers {
    calls: HashMap<String, Vec<ExprId>>,
}

impl Callers {
    fn collect(ast: &Ast) -> Self {
        let mut calls: HashMap<String, Vec<ExprId>> = HashMap::new();
        let mut reads: HashMap<&str, usize> = HashMap::new();
        for (i, e) in ast.exprs.iter().enumerate() {
            match e {
                Expr::Call { callee, .. } => {
                    if let Expr::Ident(f) = ast.get_expr(*callee) {
                        calls.entry(f.clone()).or_default().push(ExprId(i as u32));
                    }
                }
                Expr::Ident(n) => *reads.entry(n.as_str()).or_default() += 1,
                _ => {}
            }
        }
        calls.retain(|f, cs| reads.get(f.as_str()) == Some(&cs.len()));
        Callers { calls }
    }

    /// The closure literals handed to parameter `i` of `f`, when every
    /// call hands one.
    fn args(&self, ast: &Ast, f: &str, i: usize) -> Option<Vec<String>> {
        self.calls
            .get(f)?
            .iter()
            .map(|c| match ast.get_expr(*c) {
                Expr::Call { args, .. } => lifted_name(ast, *args.get(i)?),
                _ => None,
            })
            .collect()
    }
}

fn param_ann(stmts: &[Stmt], f: &str, i: usize) -> Option<String> {
    let mut stack: Vec<&Stmt> = stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::FnDecl { name, params, .. } = s
            && name == f
        {
            return params.get(i)?.type_ann.clone();
        }
        push_child_stmts(s, &mut stack);
    }
    None
}

fn current_rets(stmts: &[Stmt]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut stack: Vec<&Stmt> = stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::FnDecl {
            name,
            return_type: Some(ann),
            ..
        } = s
        {
            out.insert(name.clone(), ann.clone());
        }
        push_child_stmts(s, &mut stack);
    }
    out
}

fn let_ann(stmts: &[Stmt], at: ExprId) -> Option<String> {
    let mut stack: Vec<&Stmt> = stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::LetDecl { type_ann, init, .. } = s
            && *init == at
        {
            return type_ann.clone();
        }
        push_child_stmts(s, &mut stack);
    }
    None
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
mod tests {
    use super::*;

    #[test]
    fn inner_return_takes_the_closure_repr() {
        assert_eq!(
            align_ret(
                "__cls()->(__fn(number)->(number))",
                "__cls(number)->(number)"
            ),
            "__cls()->(__cls(number)->(number))"
        );
    }

    #[test]
    fn a_bare_inner_return_keeps_its_spelling() {
        let a = "__cls()->(__fn(number)->(number))";
        assert_eq!(align_ret(a, "__fn(number)->(number)"), a);
    }

    #[test]
    fn nullable_and_nested_levels_align() {
        assert_eq!(
            align_ret(
                "__fn()->(__fn()->(__nullable(__fn(number)->(unknown))))",
                "__cls()->(__nullable(__cls(number)->(number)))"
            ),
            "__fn()->(__cls()->(__nullable(__cls(number)->(unknown))))"
        );
    }

    fn pass_output(src: &str) -> Ast {
        let toks = crate::lexer::tokenize(src).expect("lex");
        let mut ast = crate::parser::parse(src, &toks).expect("parse");
        crate::ast::lift_arrow_fns(&mut ast);
        super::super::tag_closure_arg_params(&mut ast);
        ast
    }

    fn ret_ann(ast: &Ast, f: &str) -> String {
        current_rets(&ast.stmts).remove(f).expect("annotated decl")
    }

    #[test]
    fn a_returned_literal_relaying_a_closure_retags_the_inner_return() {
        let ast = pass_output(
            "const f: (x: number) => number = (x) => x + 1;\n\
             function mk(): () => (x: number) => number { return () => f; }\n\
             console.log(mk()()(1));\n",
        );
        assert_eq!(ret_ann(&ast, "mk"), "__cls()->(__cls(number)->(number))");
    }

    #[test]
    fn a_returned_literal_handing_back_a_declared_fn_keeps_the_bare_lane() {
        let ast = pass_output(
            "function inc(x: number): number { return x + 1; }\n\
             function mk(): () => (x: number) => number { return () => inc; }\n\
             console.log(mk()()(1));\n",
        );
        assert_eq!(ret_ann(&ast, "mk"), "__cls()->(__fn(number)->(number))");
    }

    #[test]
    fn a_parameter_read_as_a_value_keeps_its_spelling() {
        let src = "const f: (x: number) => number = (x) => x + 1;\n\
                   function app(p: () => (x: number) => number): number { return p()(1); }\n";
        let direct = pass_output(&format!("{src}app(() => f);\n"));
        let aliased = pass_output(&format!("{src}const a = app;\napp(() => f);\n"));
        let ann = |ast: &Ast| param_ann(&ast.stmts, "app", 0).expect("param ann");
        assert_eq!(ann(&direct), "__cls()->(__cls(number)->(number))");
        assert_eq!(ann(&aliased), "__cls()->(__fn(number)->(number))");
    }

    #[test]
    fn a_non_fn_return_is_left_alone() {
        assert_eq!(
            align_ret("__cls()->(number)", "number"),
            "__cls()->(number)"
        );
        assert!(split("__mth()->(number)").is_none());
    }
}
