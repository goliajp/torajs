//! bug-327 C2 — closure-valued arguments into `__fn(...)`-annotated
//! params.
//!
//! Fn-typed param annotations map to `Type::FnSig` (bare-fn-pointer
//! direct dispatch — the P3 narrow-surface ABI; see
//! cases#closure-abi-broad-surface). Anonymous function expressions
//! (`f(function() {})`, `f(() => {})`) lower to closure env blocks
//! (`Type::Closure`), so the callee's `thunk()` `blr`'d into the env
//! block's heap header — SIGBUS. This crashed every test262
//! `assert.throws` case at the `__t262_throws_runtime(thunk)` call
//! (284 of the 309 listed bug-bucket entries).
//!
//! Fix, keeping the hot path narrow: only the params that actually
//! receive a closure-shaped argument anywhere in the program are
//! retagged `__fn(` → `__cls(` (env-first CallIndirect ABI). Named-fn
//! arguments at those same params are wrapped in the existing
//! `__forward_<name>` zero-capture closure shape so both value shapes
//! reach the slot uniformly (mirrors
//! `synthesize_fn_to_closure_forwarders`'s ObjectLit arm). Params that
//! only ever see named-fn references keep direct dispatch — `reduce(xs,
//! add1)`-style hot sites are untouched.
//!
//! Pipeline position: after `lift_arrow_fns` (function expressions are
//! `Expr::Closure` by then), before `synthesize_fn_to_closure_forwarders`
//! (shared `__forward_*` namespace; both passes skip already-synthesized
//! forwarders).
//!
//! bug-553 (RFC 20260705 chunk 553) — the **return lane** mirror:
//! `function keep(f: (n) => n): (n) => n { return f; }` kept the
//! `__fn(` return annotation, so the closure env pointer flowed out
//! through the FnSig lane and the caller's `held(7)` `blr`'d the heap
//! header — same SIGBUS family. Fns whose `__fn(`-annotated return
//! yields a closure-shaped value anywhere are retagged `__cls(` on the
//! return type (an unannotated fn yielding one joins the lane with no
//! annotation to retag); `return g` named-fn sites in those fns get the same
//! `__forward_<g>` wrap; a `let h = keep(...)` result joins the
//! closure-holding idents so downstream params mark transitively.
//!
//! Approximations (sound, both directions):
//!  - Call sites are collected by a linear arena scan, so dead exprs
//!    from earlier desugars may over-mark a param. Over-marking only
//!    costs that one cold param its direct-dispatch ABI; correctness
//!    is preserved by the forwarder wrap.
//!  - Closure-holding idents are `let x = <Expr::Closure>` bindings
//!    (plus ret-marked call results) collected per-name program-wide
//!    (no scope precision). A miss (closure reaching a param or a
//!    return through a ternary, a re-assignment...) leaves that call
//!    site exactly as broken as it is today — plan-state L3b tracks
//!    the residue.

mod children;
pub(crate) mod decl_table;
pub(crate) mod defaults;
pub(crate) mod fn_repr;
mod join_arms;
mod marking;
mod nested_ret;
mod shape;
pub(crate) mod slot_bind;
pub(crate) mod slot_walk;

use crate::ast::type_ann::fnsig::is_bare_fn;
use crate::ast::{Ast, Expr, ExprId, Stmt};
pub(crate) use children::push_child_stmts;
use decl_table::{DeclId, Scopes, Site};
pub(crate) use shape::is_closure_shaped;
use shape::is_closure_valued;
use std::collections::{HashMap, HashSet};

/// Does this annotation parse to `Type::FnSig` at the SSA layer?
/// `(() => number) | null` is spelled `__null(__fn()->(number))`
/// and lowers to that same FnSig (see the retag sibling's
/// `retag_to_cls` for why the wrapper is transparent here), so it has
/// to come off before the test — otherwise the param is invisible to
/// the marking below and takes a closure cell down the bare-pointer
/// lane.
pub(crate) fn is_fnsig_ann(ann: &Option<String>) -> bool {
    matches!(ann, Some(s) if {
        let t = s.trim_start();
        is_bare_fn(crate::ast::type_ann::nullish::nullish_marker(t).map(|(_, r)| r).unwrap_or(t))
    })
}

pub fn tag_closure_arg_params(ast: &mut Ast) {
    fn_repr::shadow(ast);
    let mut d = marking::Decls::collect(ast);
    if d.fn_params.is_empty() && d.fn_returns.is_empty() {
        return;
    }
    let nested_rets = nested_ret::NestedRets::collect(ast, &d.fn_returns);
    let mut m = marking::Marks::seed(ast, &d);
    m.fixpoint(ast, &d, &nested_rets);
    if m.marked.is_empty() && m.ret_marked.is_empty() {
        return;
    }

    // ── Retag the marked params' / returns' annotations in place.
    crate::ast_closure_param_tag_retag::retag_fn_decls(&mut ast.stmts, &m.marked);
    crate::ast_closure_param_tag_retag::retag_fn_return_types(&mut ast.stmts, &m.ret_marked);
    for (f, p) in std::mem::take(&mut m.spread_boxed) {
        ast.argv_boxed_params.entry(f).or_default().insert(p);
    }
    nested_rets.align(ast, &m.ret_marked);

    // Alias-let init sites the fixpoint elected for the wrap — their
    // rewrite rides the same forwarder machinery as direct named-fn
    // argument sites, and in arena order as those are: the forwarder
    // decls land in the order their targets first appear.
    let mut alias_init_sites: Vec<(ExprId, String)> = (m.alias_wraps.iter())
        .filter_map(|x| m.fn_alias_lets.get(x).cloned())
        .collect();
    alias_init_sites.sort_unstable_by_key(|(e, _)| *e);
    crate::ast_closure_param_tag_wrap::wrap_named_fn_values(
        ast,
        &d.fn_params,
        &d.fn_returns,
        &d.fn_sigs,
        &m.marked,
        &m.ret_marked,
        (&m.cells, &m.scopes),
        &alias_init_sites,
        &mut d.existing_forwarders,
    );
    crate::ast_closure_param_tag_axes::wrap_ns_static_values(
        ast,
        &d.fn_params,
        &d.fn_returns,
        &m.marked,
        &m.ret_marked,
        &m.scopes,
        &mut d.existing_forwarders,
    );
}

/// One return-lane round of [`tag_closure_arg_params`]'s fixpoint: a
/// fn whose return sites yield a closure-shaped value (any value, for
/// an unannotated fn) is ret-marked. True when it marked one.
fn mark_closure_returns(
    ast: &Ast,
    fn_returns: &HashMap<String, Vec<ExprId>>,
    unannotated: &HashSet<String>,
    held: Held,
    ret_marked: &mut HashSet<String>,
) -> bool {
    let mut changed = false;
    for (fname, rets) in fn_returns {
        let valued = |r: ExprId| is_closure_valued(ast, r, held, ret_marked);
        let shaped = |r: ExprId| is_closure_shaped(ast, r, held, ret_marked);
        let yields: &dyn Fn(ExprId) -> bool = if unannotated.contains(fname) {
            &valued
        } else {
            &shaped
        };
        if !ret_marked.contains(fname) && rets.iter().any(|r| yields(*r)) {
            ret_marked.insert(fname.clone());
            changed = true;
        }
    }
    changed
}

/// One round of [`tag_closure_arg_params`]'s fixpoint: a binding
/// bound or assigned to a call that hands back a closure cell (a
/// ret-marked fn's call, or a keyed `mk()()`), or to a binding that
/// holds one (`let v: F | undefined = dbl` and `v = dbl` copy `dbl`'s
/// cell), holds a closure. True when it added one.
fn mark_closure_lets(
    ast: &Ast,
    ret_marked: &HashSet<String>,
    (cells, scopes): (&mut HashSet<DeclId>, &Scopes),
) -> bool {
    let holds_cell = |e: ExprId, cells: &HashSet<DeclId>| match ast.get_expr(e) {
        Expr::Call { callee, .. } => shape::callee_marked(ast, scopes, *callee, ret_marked),
        Expr::Ident(_) | Expr::UndefSlot(_) => scopes.decls_of(e).any(|d| cells.contains(&d)),
        _ => false,
    };
    let mut gained: Vec<DeclId> = Vec::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::LetDecl { init, .. } = s
            && holds_cell(*init, cells)
        {
            gained.extend(scopes.at(&Site::Let(*init)));
        }
        push_child_stmts(s, &mut stack);
    }
    for e in &ast.exprs {
        if let Expr::Assign { target, value } = e
            && matches!(ast.get_expr(*target), Expr::Ident(_) | Expr::UndefSlot(_))
            && holds_cell(*value, cells)
        {
            gained.extend(scopes.decls_of(*target));
        }
    }
    let mut changed = false;
    for d in gained {
        changed |= cells.insert(d);
    }
    changed
}

/// The closure-holding declarations, and which declaration each read
/// names (see the slot_bind sibling).
pub(crate) type Held<'a> = (&'a HashSet<DeclId>, &'a Scopes);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::lift_arrow_fns;
    use crate::lexer::tokenize;
    use crate::parser::parse;

    fn pass_output(src: &str) -> Ast {
        let toks = tokenize(src).expect("lex");
        let mut ast = parse(src, &toks).expect("parse");
        lift_arrow_fns(&mut ast);
        tag_closure_arg_params(&mut ast);
        ast
    }

    fn fn_param_ann(ast: &Ast, fn_name: &str, idx: usize) -> Option<String> {
        for s in &ast.stmts {
            if let Stmt::FnDecl { name, params, .. } = s
                && name == fn_name
            {
                return params[idx].type_ann.clone();
            }
        }
        None
    }

    #[test]
    fn closure_let_alias_call_retags_lifted_param() {
        // r549 — the arrow is called by its binding name; the lifted
        // decl's user param sits behind the synthetic `__env`.
        let ast = pass_output("const t = (f: () => number) => f();\nconsole.log(t(() => 1));\n");
        let lifted = ast
            .stmts
            .iter()
            .find_map(|s| match s {
                Stmt::FnDecl { name, params, .. }
                    if name.starts_with("__closure_") && params.iter().any(|p| p.name == "f") =>
                {
                    Some(name.clone())
                }
                _ => None,
            })
            .expect("lifted decl for t");
        let idx = 1;
        let ann = fn_param_ann(&ast, &lifted, idx).unwrap();
        assert!(ann.starts_with("__cls("), "expected __cls retag, got {ann}");
    }

    #[test]
    fn anon_fn_arg_retags_param() {
        let ast =
            pass_output("function f(thunk: () => void): void { thunk(); }\nf(function() {});\n");
        let ann = fn_param_ann(&ast, "f", 0).unwrap();
        assert!(ann.starts_with("__cls("), "expected __cls retag, got {ann}");
    }

    #[test]
    fn destructured_binding_arg_retags_param() {
        // `{ g }` binds `let g = src.g`: a slot read, so a cell
        let ast = pass_output(
            "function m(f: (x: number) => number): number { return f(1); }\n\
             function o({ g }: { g: (x: number) => number }) { return m(g); }\n",
        );
        let ann = fn_param_ann(&ast, "m", 0).unwrap();
        assert!(ann.starts_with("__cls("), "expected __cls retag, got {ann}");
    }

    #[test]
    fn slot_read_binding_elsewhere_keeps_named_fn_wrap() {
        // `const inc = o.inc` in another function names a number; the
        // top-level `inc` reaching the retagged param still wraps
        let ast = pass_output(
            "function m(f: (x: number) => number): number { return f(1); }\n\
             function inc(x: number): number { return x + 1; }\n\
             function c(o: { inc: number }) { const inc = o.inc; return inc; }\n\
             m((x) => x); m(inc);\n",
        );
        let wrapped = ast
            .exprs
            .iter()
            .any(|e| matches!(e, Expr::Closure { fn_name, .. } if fn_name == "__forward_inc"));
        assert!(wrapped, "expected `inc` wrapped into __forward_inc");
    }

    #[test]
    fn named_fn_arg_keeps_fnsig() {
        let ast = pass_output(
            "function f(thunk: () => void): void { thunk(); }\nfunction g(): void {}\nf(g);\n",
        );
        let ann = fn_param_ann(&ast, "f", 0).unwrap();
        assert!(
            ann.starts_with("__fn("),
            "no closure arg → no retag, got {ann}"
        );
    }

    #[test]
    fn spread_fed_params_retag() {
        // a spread call passes every argument as an `any` element, the
        // one before the spread too: each fn-typed slot takes a cell and
        // its calls ride the boxed entry
        let ast = pass_output(
            "function p(a: (n: number) => number, b: (n: number) => number, \
             c: (n: number) => number): number { return a(1) + b(1) + c(1); }\n\
             function one(n: number): number { return n; }\n\
             const fs: ((n: number) => number)[] = [one];\n\
             p(one, ...fs);\n",
        );
        for i in 0..3 {
            assert!(fn_param_ann(&ast, "p", i).unwrap().starts_with("__cls("));
        }
        let boxed = ast.boxed_params_of("p").expect("p's params are boxed");
        assert!(["a", "b", "c"].iter().all(|n| boxed.contains(*n)));
    }

    #[test]
    fn closure_via_local_var_retags() {
        let ast = pass_output(
            "function f(thunk: () => void): void { thunk(); }\nlet h = function() {};\nf(h);\n",
        );
        let ann = fn_param_ann(&ast, "f", 0).unwrap();
        assert!(ann.starts_with("__cls("), "expected __cls retag, got {ann}");
    }

    #[test]
    fn named_fn_arg_at_retagged_param_gets_forwarder() {
        let ast = pass_output(
            "function f(thunk: () => void): void { thunk(); }\nfunction g(): void {}\nf(function() {});\nf(g);\n",
        );
        // param retagged by the anon arg…
        let ann = fn_param_ann(&ast, "f", 0).unwrap();
        assert!(ann.starts_with("__cls("));
        // …and the named arg now reaches it as a forwarder closure.
        assert!(
            ast.stmts.iter().any(|s| matches!(
                s,
                Stmt::FnDecl { name, .. } if name == "__forward_g"
            )),
            "expected __forward_g decl"
        );
        let has_fwd_closure_arg = ast
            .exprs
            .iter()
            .any(|e| matches!(e, Expr::Closure { fn_name, .. } if fn_name == "__forward_g"));
        assert!(has_fwd_closure_arg, "f(g) arg should be rewritten");
    }

    fn fn_ret_ann(ast: &Ast, fn_name: &str) -> Option<String> {
        for s in &ast.stmts {
            if let Stmt::FnDecl {
                name, return_type, ..
            } = s
                && name == fn_name
            {
                return return_type.clone();
            }
        }
        None
    }

    #[test]
    fn returned_closure_param_retags_return() {
        // bug-553 repro shape: param marked by the closure arg, and the
        // `return f` passthrough marks the return lane too.
        let ast = pass_output(
            "function keep(f: (n: number) => number): (n: number) => number { return f; }\nlet held = keep((n: number) => n * 3);\nheld(7);\n",
        );
        assert!(fn_param_ann(&ast, "keep", 0).unwrap().starts_with("__cls("));
        assert!(fn_ret_ann(&ast, "keep").unwrap().starts_with("__cls("));
    }

    #[test]
    fn returned_closure_literal_retags_return() {
        let ast = pass_output(
            "function make(): (n: number) => number { return (n: number) => n + 10; }\nlet m = make();\nm(5);\n",
        );
        assert!(fn_ret_ann(&ast, "make").unwrap().starts_with("__cls("));
    }

    #[test]
    fn returned_named_fn_only_keeps_fnsig_return() {
        let ast = pass_output(
            "function double(n: number): number { return n * 2; }\nfunction choose(): (n: number) => number { return double; }\nlet c = choose();\nc(3);\n",
        );
        assert!(fn_ret_ann(&ast, "choose").unwrap().starts_with("__fn("));
    }

    #[test]
    fn named_fn_return_in_ret_marked_fn_gets_forwarder() {
        let ast = pass_output(
            "function double(n: number): number { return n * 2; }\nfunction chooseMix(flag: boolean): (n: number) => number { if (flag) { return (n: number) => n + 100; } return double; }\nchooseMix(true);\n",
        );
        assert!(fn_ret_ann(&ast, "chooseMix").unwrap().starts_with("__cls("));
        assert!(
            ast.stmts.iter().any(|s| matches!(
                s,
                Stmt::FnDecl { name, .. } if name == "__forward_double"
            )),
            "expected __forward_double decl"
        );
        let has_fwd_return = ast
            .exprs
            .iter()
            .any(|e| matches!(e, Expr::Closure { fn_name, .. } if fn_name == "__forward_double"));
        assert!(has_fwd_return, "return double should be rewritten");
    }

    #[test]
    fn ret_marked_call_result_marks_downstream_param() {
        // let h = keep(closure) → h is closure-holding → useIt's param marks.
        let ast = pass_output(
            "function keep(f: (n: number) => number): (n: number) => number { return f; }\nfunction useIt(g: (n: number) => number): number { return g(9); }\nlet h = keep((n: number) => n * 3);\nuseIt(h);\n",
        );
        assert!(
            fn_param_ann(&ast, "useIt", 0)
                .unwrap()
                .starts_with("__cls(")
        );
    }

    #[test]
    fn replace_cb_param_retags_and_wraps_named_arg() {
        // chunk 631 — a fn-typed param consumed as a functional
        // replaceValue retags even though its only call site passes a
        // named fn, and that arg gets the forwarder wrap.
        let ast = pass_output(
            "function up(s: string): string { return s; }\nfunction g(cb: (s: string) => string): void { \"a\".replace(\"a\", cb); }\ng(up);\n",
        );
        let ann = fn_param_ann(&ast, "g", 0).unwrap();
        assert!(ann.starts_with("__cls("), "expected __cls retag, got {ann}");
        assert!(
            ast.stmts.iter().any(|s| matches!(
                s,
                Stmt::FnDecl { name, .. } if name == "__forward_up"
            )),
            "expected __forward_up decl"
        );
        let has_fwd_arg = ast
            .exprs
            .iter()
            .any(|e| matches!(e, Expr::Closure { fn_name, .. } if fn_name == "__forward_up"));
        assert!(has_fwd_arg, "g(up) arg should be rewritten");
    }

    #[test]
    fn replace_cb_name_elsewhere_leaves_unrelated_param() {
        // A replace cb that is a plain local (not any fn's param name)
        // seeds nothing — unrelated fn-typed params keep direct dispatch.
        let ast = pass_output(
            "function f(thunk: () => void): void { thunk(); }\nfunction id(s: string): string { return s; }\nf(id);\nlet r = (m: string): string => m;\n\"a\".replace(\"a\", r);\n",
        );
        let ann = fn_param_ann(&ast, "f", 0).unwrap();
        assert!(ann.starts_with("__fn("), "no seed expected, got {ann}");
    }

    #[test]
    fn fnsig_param_into_marked_param_backward_marks() {
        // chunk 632 / probe p631c shape: g3 marked by a closure call
        // site; h passes its own fn-typed param into g3 — the backward
        // round marks h's param and h(up) gets the forwarder wrap.
        let ast = pass_output(
            "function up(s: string): string { return s; }\nfunction g3(cb: (s: string) => string): void { cb(\"x\"); }\nfunction h(cb2: (s: string) => string): void { g3(cb2); }\ng3((s: string): string => s + \"!\");\nh(up);\n",
        );
        assert!(fn_param_ann(&ast, "g3", 0).unwrap().starts_with("__cls("));
        assert!(fn_param_ann(&ast, "h", 0).unwrap().starts_with("__cls("));
        assert!(
            ast.exprs
                .iter()
                .any(|e| matches!(e, Expr::Closure { fn_name, .. } if fn_name == "__forward_up")),
            "h(up) arg should be rewritten"
        );
    }

    #[test]
    fn backward_round_resolves_the_name_where_the_call_sits() {
        // `run` only shares its param's name with the forwarding `h`;
        // the object-literal method receives no closure at all
        let ast = pass_output(
            "function up(s: string): string { return s; }\nfunction g3(cb: (s: string) => string): void { cb(\"x\"); }\nfunction h(cb: (s: string) => string): void { g3(cb); }\nfunction run(cb: (s: string) => string): void { cb(\"y\"); }\nconst o = { k(cb: (s: string) => string) { cb(\"z\"); } };\ng3((s: string): string => s);\nh(up);\nrun(up);\no.k(up);\n",
        );
        assert!(fn_param_ann(&ast, "h", 0).unwrap().starts_with("__cls("));
        assert!(fn_param_ann(&ast, "run", 0).unwrap().starts_with("__fn("));
        let ks: Vec<String> = ast
            .exprs
            .iter()
            .filter_map(|e| match e {
                Expr::ObjectLit { fields } => {
                    fields.iter().find_map(|(_, v)| match ast.get_expr(*v) {
                        Expr::Closure { fn_name, .. } => Some(fn_name.clone()),
                        _ => None,
                    })
                }
                _ => None,
            })
            .collect();
        assert_eq!(ks.len(), 1);
        assert!(fn_param_ann(&ast, &ks[0], 1).unwrap().starts_with("__fn("));
    }

    #[test]
    fn objlit_method_param_marked_through_member_calls() {
        // an arrow at `o.k(...)` marks the method's param, and the
        // param a function forwards there follows it
        let ast = pass_output(
            "const o = { k(cb: (s: string) => string) { cb(\"z\"); } };\nfunction fwd(cb: (s: string) => string): void { o.k(cb); }\no.k((s: string): string => s);\n",
        );
        assert!(fn_param_ann(&ast, "fwd", 0).unwrap().starts_with("__cls("));
    }

    #[test]
    fn pure_named_fn_chain_stays_direct_dispatch() {
        // No marked slot anywhere — the backward round must not touch
        // a named-fn-only forwarding chain.
        let ast = pass_output(
            "function up(s: string): string { return s; }\nfunction g3(cb: (s: string) => string): void { cb(\"x\"); }\nfunction h(cb2: (s: string) => string): void { g3(cb2); }\nh(up);\n",
        );
        assert!(fn_param_ann(&ast, "g3", 0).unwrap().starts_with("__fn("));
        assert!(fn_param_ann(&ast, "h", 0).unwrap().starts_with("__fn("));
    }

    #[test]
    fn ns_static_member_arg_retags_param() {
        // bug-327 third value shape: `Math.sin` outside a call
        // position is the interned dispatcher cell (Type::Closure),
        // so the receiving param needs the env-first ABI.
        let ast = pass_output(
            "function apply1(f: (n: number) => number, x: number): number { return f(x); }\napply1(Math.sin, 0);\n",
        );
        let ann = fn_param_ann(&ast, "apply1", 0).unwrap();
        assert!(ann.starts_with("__cls("), "expected __cls retag, got {ann}");
        // …and the member arg is wrapped: the cell's fn_addr is the
        // RFC B4 loud reject, so the typed lane needs a real closure.
        assert!(
            ast.stmts.iter().any(|s| matches!(
                s,
                Stmt::FnDecl { name, .. } if name == "__forward_ns_Math_sin"
            )),
            "expected __forward_ns_Math_sin decl"
        );
        assert!(
            ast.exprs.iter().any(|e| matches!(
                e,
                Expr::Closure { fn_name, .. } if fn_name == "__forward_ns_Math_sin"
            )),
            "apply1(Math.sin, ...) arg should be rewritten"
        );
    }

    #[test]
    fn member_arg_retags_closure() {
        // A member read IS closure-shaped: a fn value living in a
        // slot (struct field / array element / namespace static) is
        // Closure repr across the board, so the receiving param must
        // leave the bare-pointer lane. The old expectation (`no
        // retag`) preserved exactly the bug-327 fourth-shape SIGBUS —
        // `o.m` here is an objlit fn-expr field, a Closure cell.
        let ast = pass_output(
            "function f(thunk: () => void): void { thunk(); }\nlet o = { m: function() {} };\nf(o.m);\n",
        );
        let ann = fn_param_ann(&ast, "f", 0).unwrap();
        assert!(ann.starts_with("__cls("), "member arg retags, got {ann}");
    }

    #[test]
    fn marked_param_propagates_transitively() {
        let ast = pass_output(
            "function inner(cb: () => void): void { cb(); }\nfunction outer(t: () => void): void { inner(t); }\nouter(function() {});\n",
        );
        let outer_ann = fn_param_ann(&ast, "outer", 0).unwrap();
        let inner_ann = fn_param_ann(&ast, "inner", 0).unwrap();
        assert!(outer_ann.starts_with("__cls("), "outer: {outer_ann}");
        assert!(inner_ann.starts_with("__cls("), "inner: {inner_ann}");
    }

    const RUN: &str = "function run(cb: (x: number) => number): number { return cb(3); }\n";
    const NESTED: &str = "(f: (g: (x: number) => number) => number";

    #[test]
    fn fn_passed_to_a_nested_fn_typed_slot_takes_closure_params() {
        let src =
            format!("{RUN}function hof{NESTED}): number {{ return f((x) => x); }}\nhof(run);\n");
        let ast = pass_output(&src);
        let run_ann = fn_param_ann(&ast, "run", 0).unwrap();
        let hof_ann = fn_param_ann(&ast, "hof", 0).unwrap();
        assert!(run_ann.starts_with("__cls("), "run: {run_ann}");
        assert!(hof_ann.starts_with("__fn("), "hof keeps its own: {hof_ann}");
    }

    #[test]
    fn fn_typed_param_fed_to_a_nested_slot_takes_closure_repr() {
        let src = format!(
            "{RUN}function pass{NESTED}, g2: (x: number) => number): number {{ return f(g2); }}\n"
        );
        let ast = pass_output(&src);
        let g2_ann = fn_param_ann(&ast, "pass", 1).unwrap();
        assert!(g2_ann.starts_with("__cls("), "g2: {g2_ann}");
    }

    #[test]
    fn forwarder_of_a_retagged_fn_takes_its_closure_params() {
        // `lam`'s params are closure repr, so `run` reaches it as its
        // forwarder, which hands `cb` on to `run` unchanged
        let src = format!("{RUN}const lam = {NESTED}): number => f((x) => x);\nlam(run);\n");
        let ast = pass_output(&src);
        let fwd = ast
            .stmts
            .iter()
            .find_map(|s| match s {
                Stmt::FnDecl { name, params, .. } if name == "__forward_run" => Some(params),
                _ => None,
            })
            .expect("forwarder for run");
        let cb = fwd.iter().find(|p| p.name == "cb").expect("cb param");
        let ann = cb.type_ann.as_deref().unwrap();
        assert!(ann.starts_with("__cls("), "forwarder cb: {ann}");
    }

    #[test]
    fn unannotated_fn_returning_a_closure_retags_the_receiving_param() {
        let ast = pass_output(
            "function mk(k: number) { return (y: number) => y + k; }\n\
             function caller(h: (y: number) => number) { return h(1); }\n\
             caller(mk(1));\n",
        );
        let ann = fn_param_ann(&ast, "caller", 0).unwrap();
        assert!(ann.starts_with("__cls("), "expected __cls retag, got {ann}");
    }

    #[test]
    fn unannotated_fn_returning_a_slot_read_is_not_a_closure_source() {
        // `inc` below is a local number; the top-level `inc` keeps the
        // direct lane
        let ast = pass_output(
            "function first(a: number[]) { return a[0]; }\n\
             function inc(x: number) { return x + 1; }\n\
             function apply(f: (x: number) => number) { return f(1); }\n\
             function other() { const inc = first([5]); return inc; }\n\
             console.log(other(), apply(inc));\n",
        );
        let ann = fn_param_ann(&ast, "apply", 0).unwrap();
        assert!(ann.starts_with("__fn("), "expected __fn kept, got {ann}");
    }

    /// `op`'s parameter annotation once `other` binds `h` to `local`
    /// and the top level passes its own function `h` to `op`.
    fn op_ann_beside(local: &str) -> String {
        let src = format!(
            "function h(x: number): number {{ return x / 2; }}\n\
             function mk(k: number): F {{ return (y: number) => y + k; }}\n\
             function op(f: F) {{ return f(1); }}\n\
             {local}\n\
             console.log(op(h));\n"
        );
        let src = src.replace(": F", ": (x: number) => number");
        fn_param_ann(&pass_output(&src), "op", 0).unwrap()
    }

    #[test]
    fn a_closure_binding_does_not_make_the_same_name_a_cell() {
        let shapes = [
            "function other() { const h = () => 1; return h(); }",
            "function other() { let h: F = (y) => y; h = mk(2); return h(1); }",
            "function run(h: F) { return h(1); }\nrun((x) => x + 1);",
            "function other() { try { throw 1; } catch (h) { const h2 = () => h; return h2(); } }",
        ];
        for local in shapes {
            let ann = op_ann_beside(local);
            assert!(
                ann.starts_with("__fn("),
                "{local}: expected __fn kept, got {ann}"
            );
        }
        // the local itself reaching `op` still retags it
        let own = op_ann_beside("function other() { const h = (x: number) => x; return op(h); }");
        assert!(own.starts_with("__cls("), "expected __cls retag, got {own}");
    }

    #[test]
    fn a_call_through_a_local_arrow_marks_that_arrow_not_the_same_named_fn() {
        let ast = pass_output(
            "function h(x: number): number { return x / 2; }\n\
             function op(a: (x: number) => number, n: number) { return a(n); }\n\
             function user() {\n\
               const op = (n: number, f: (x: number) => number) => f(n);\n\
               return op(1, (x: number) => x + 1);\n\
             }\n\
             console.log(user(), op(h, 4));\n",
        );
        let top = fn_param_ann(&ast, "op", 0).unwrap();
        assert!(top.starts_with("__fn("), "expected __fn kept, got {top}");
        let lifted = (ast.stmts.iter()).find_map(|s| match s {
            Stmt::FnDecl { params, .. } if params.iter().any(|p| p.name == "f") => {
                params.iter().find(|p| p.name == "f")?.type_ann.clone()
            }
            _ => None,
        });
        let lifted = lifted.expect("lifted arrow");
        assert!(
            lifted.starts_with("__cls("),
            "expected __cls retag, got {lifted}"
        );
    }

    #[test]
    fn a_block_binding_assigned_a_closure_is_not_the_param() {
        let ast = pass_output(
            "function h(x: number): number { return x / 2; }\n\
             function q(d: (x: number) => number) { { let d: any = 0; d = () => 2; } return d(1); }\n\
             console.log(q(h));\n",
        );
        let ann = fn_param_ann(&ast, "q", 0).unwrap();
        assert!(ann.starts_with("__fn("), "expected __fn kept, got {ann}");
    }
}
