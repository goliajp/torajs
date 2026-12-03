//! The bindings and the parameters that can hold the `undefined`
//! sentinel, collected for [`super::close_sentinel_tables`].

use super::super::Analysis;
use super::{SentinelTables, is_sentinel_source};
use crate::ast::{Expr, Stmt};
use crate::ssa::id_hash::HashSet;

/// Binding names whose declaration or some assignment fills them with
/// a value that answers the sentinel.
///
/// By name and across bodies, like the other four: two functions with
/// a local `u` cost one predictable compare at the consumer, while
/// missing one prints NaN where the program should see `undefined`.
/// Walking statements rather than the expression arena is what a
/// declaration needs — a `LetDecl` is a statement, and its name is not
/// reachable from any expression id.
pub(super) fn collect_sentinel_lets(
    a: &Analysis<'_>,
    t: &SentinelTables,
    stmts: &[Stmt],
) -> HashSet<String> {
    fn walk(a: &Analysis<'_>, t: &SentinelTables, stmts: &[&Stmt], out: &mut HashSet<String>) {
        for s in stmts {
            match s {
                Stmt::LetDecl { name, init, .. } if is_sentinel_source(a, *init, t) => {
                    out.insert(name.clone());
                }
                Stmt::Expr(e) => {
                    if let Expr::Assign { target, value } = a.ast.get_expr(*e)
                        && let Expr::Ident(n) = a.ast.get_expr(*target)
                        && is_sentinel_source(a, *value, t)
                    {
                        out.insert(n.clone());
                    }
                }
                // `stmt_children_ref` stops at a nested function's
                // body on purpose — a function is its own scope, and
                // the passes that share that walker enter one
                // deliberately. This table does not work that way:
                // the doc above says "by name and across bodies",
                // and every other collector here reads the whole
                // arena. Only these two statement walkers were
                // confined to the top level, so `function f() {
                // const u = zs[9]; g(u) }` never registered `u` and
                // `g`'s typed parameter read the sentinel as a plain
                // number — `typeof p` answered "number" where the
                // same declaration one scope up answers "undefined".
                // The lowering-side mirror of this table
                // (`undef_f64_fields::prime`) has always walked fn
                // bodies; this is the analysis side catching up to
                // its own doc and to that mirror at once.
                Stmt::FnDecl { body, .. } => {
                    walk(a, t, &body.iter().collect::<Vec<_>>(), out);
                }
                _ => {}
            }
            walk(
                a,
                t,
                &crate::ast::desugar_with::walk::stmt_children_ref(s),
                out,
            );
        }
    }
    let mut out = HashSet::default();
    walk(a, t, &stmts.iter().collect::<Vec<_>>(), &mut out);
    out
}

/// The mirror of the fall-through table: which **parameters** can be
/// handed the `undefined` sentinel, rather than which returns can hand
/// one back.
///
/// A binding that receives one is recorded where it is declared
/// (`undefable_f64_lets`, at the let-decl site), so the consumers in
/// that body know to check. A parameter has no such site — its value
/// arrives from the *caller's* body, which is lowered separately — so
/// nothing ever recorded it and `h(xs[7])` printed NaN inside `h`
/// while the identical `console.log(xs[7])` at the call site printed
/// `undefined`.
///
/// Scanning the expression arena rather than walking statements
/// catches call sites at any nesting depth. Positional: argument `i`
/// names parameter `i` of the callee. Recording one is enough for
/// every call of that function to take the sentinel-aware branch,
/// which is the safe direction — the same conservative merge the
/// fall-through table makes for same-named bindings.
pub(super) fn collect_undef_sentinel_params(
    a: &Analysis<'_>,
    t: &SentinelTables,
) -> HashSet<(String, String)> {
    let mut out = HashSet::default();
    // A class method read as a value may run bare through its boxed
    // adapter, where a missing argument is `undefined` in whatever
    // slot the parameter has — no call site in the program spells
    // that, so the read itself names the parameters.
    for f in super::super::method_value::detached_methods(a) {
        for p in a.user_params(&f) {
            if p != "__this" {
                out.insert((f.clone(), p));
            }
        }
    }
    for eid in 0..a.ast.exprs.len() {
        let Expr::Call { callee, args } = a.ast.get_expr(crate::ast::ExprId(eid as u32)) else {
            continue;
        };
        let (Expr::Ident(_) | Expr::UndefSlot(_)) = a.ast.get_expr(*callee) else {
            super::super::sentinel_hof::collect_reduce_seed(a, t, *callee, args, &mut out);
            super::super::sentinel_hof::collect_hof_elem_params(a, t, *callee, args, &mut out);
            super::super::sentinel_hof::collect_promise_then_param(a, t, *callee, args, &mut out);
            continue;
        };
        // An arrow is lifted to a `__closure_N` FnDecl before this
        // analysis runs, so the call site's binding names the closures
        // whose (user-facing, past `__env`) params take the arguments.
        let fns = super::super::bound_closures::callback_fn_name(a, *callee);
        for (i, arg) in args.iter().enumerate() {
            if is_sentinel_source(a, *arg, t) {
                super::super::sentinel_hof::taint_param(a, &fns, i, &mut out);
            }
        }
        // A spread stands for an unknown number of arguments, so every
        // parameter from its position on may be one the list does not
        // reach, which the spread lanes bind to undefined (§10.2.11).
        if let Some(k) = args
            .iter()
            .position(|x| matches!(a.ast.get_expr(*x), Expr::Spread { .. }))
        {
            let width = fns.iter().map(|f| a.user_params(f).len()).max();
            for i in k..width.unwrap_or(0) {
                super::super::sentinel_hof::taint_param(a, &fns, i, &mut out);
            }
        }
    }
    out
}
