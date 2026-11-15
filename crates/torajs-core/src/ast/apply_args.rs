//! Default-arg call-site desugar pass.
//!
//! Chunk 351 — extracted from ast.rs. `apply_default_args` pads every
//! `Expr::Call` to match its callee's default-value list; it also
//! handles the sibling-shape `obj.method(args)` case by grouping
//! `__cm_<C>__<method>` FnDecls by method name and applying the common
//! defaults when every owner agrees.
//!
//! Its sibling `apply_rest_args` sits in `apply_rest_args.rs` (file-size
//! split); they share only `peel_hidden_params`, which lives with the
//! callee default table in `apply_args_table.rs`.
//! `pub` because torajs-cli main / cmd_build / lsp / repl call it at
//! `torajs_core::ast::apply_default_args` (the `pub use` in ast.rs).

use super::{Ast, Expr, ExprId, PropKey, Stmt};
use std::collections::{HashMap, HashSet};

pub(crate) use super::apply_args_table::{collect_fn_defaults, peel_hidden_params};

/// Fold one method's default list into the Member-callee padding
/// table. Same-named methods from different owners stay compatible
/// only when their defaults agree — same arity, same defaulted
/// positions, and literal defaults with equal values (different
/// ExprIds for the same `Number(0.0)` literal count as equal; a
/// non-literal default never matches another owner's). A
/// disagreement evicts the name: padding a wrong default is a
/// silent-wrong, an unpadded call is an honest arity error.
fn merge_method_defaults(
    ast: &Ast,
    mname: &str,
    user_defaults: Vec<Option<ExprId>>,
    method_defaults: &mut HashMap<String, Vec<Option<ExprId>>>,
    method_conflict: &mut std::collections::HashSet<String>,
) {
    if !user_defaults.iter().any(|d| d.is_some()) {
        return;
    }
    if method_conflict.contains(mname) {
        return;
    }
    match method_defaults.get(mname) {
        None => {
            method_defaults.insert(mname.to_string(), user_defaults);
        }
        Some(existing) => {
            let compatible = existing.len() == user_defaults.len()
                && existing
                    .iter()
                    .zip(&user_defaults)
                    .all(|(a, b)| match (a, b) {
                        (None, None) => true,
                        (Some(x), Some(y)) => x == y || same_literal(ast, *x, *y),
                        _ => false,
                    });
            if !compatible {
                method_conflict.insert(mname.to_string());
                method_defaults.remove(mname);
            }
        }
    }
}

/// Method names the by-name default table must refuse to serve.
///
/// That table exists for a receiver this pass cannot resolve, so it
/// may only carry what EVERY owner of the name agrees on. Two kinds
/// of row break that, and both are the rule `merge_method_defaults`
/// already states — a wrong default is a silent wrong, an unpadded
/// call is an honest arity error:
///
/// - **A variadic row.** What the table would supply to it is not the
///   omitted argument the language owes (§10.2.11) but an EXTRA one:
///   it lands in the tail, so an unrelated class's `q = 3` reached a
///   `f(x, ...r)` as `r = [3]`.
/// - **A row of the same arity that declares no default at all.** The
///   merge only ever walks rows that HAVE defaults, so a plain
///   `m(x, y)` beside an `m(x, y = 5)` never registered its
///   disagreement and took the 5 (`B:1:5` where the language owes
///   undefined). Arity is part of the test on purpose: a row of a
///   DIFFERENT shape is a different method that happens to share a
///   name — `class It { next() {} }` must not evict the resume slot
///   every desugared generator's one-param `next` is padded with.
///
/// Seeded as a conflict rather than filtered at the call site because
/// a conflict is what the name being ambiguous MEANS here; a receiver
/// this pass DOES resolve still reads the row's own defaults, one
/// branch earlier in `member_call_defaults`.
fn unservable_method_names(ast: &Ast) -> std::collections::HashSet<String> {
    let mut arities: HashMap<String, std::collections::HashSet<usize>> = HashMap::new();
    let mut bare: Vec<(String, usize)> = Vec::new();
    let mut out = std::collections::HashSet::new();
    for s in &ast.stmts {
        let Stmt::FnDecl { name, params, .. } = s else {
            continue;
        };
        let Some(rest) = name.strip_prefix("__cm_") else {
            continue;
        };
        let Some(idx) = rest.rfind("__") else {
            continue;
        };
        let mname = rest[idx + 2..].to_string();
        if params.last().is_some_and(|p| p.is_rest) {
            out.insert(mname);
            continue;
        }
        // `__cm_C__M` leads with `__this`, which no Member call site
        // passes — the same slice the by-name merge takes.
        let user = &params[1.min(params.len())..];
        if user.iter().any(|p| p.default.is_some()) {
            arities.entry(mname).or_default().insert(user.len());
        } else {
            bare.push((mname, user.len()));
        }
    }
    for (mname, arity) in bare {
        if arities.get(&mname).is_some_and(|a| a.contains(&arity)) {
            out.insert(mname);
        }
    }
    out
}

/// Literal-value equality across distinct ExprIds (the merge rule's
/// "same default" test). NaN literals compare equal to themselves.
pub(super) fn same_literal(ast: &Ast, a: ExprId, b: ExprId) -> bool {
    match (ast.get_expr(a), ast.get_expr(b)) {
        (Expr::Number(x), Expr::Number(y)) => x == y || (x.is_nan() && y.is_nan()),
        (Expr::String(x), Expr::String(y)) => x == y,
        (Expr::Bool(x), Expr::Bool(y)) => x == y,
        (Expr::Null, Expr::Null) => true,
        // The materialize pass rewrites every expression default to
        // a fresh `undefined` literal per owner — same default.
        (Expr::Ident(x), Expr::Ident(y)) => x == "undefined" && y == "undefined",
        _ => false,
    }
}

/// Synthetic-fn classifier, shared by the let-alias walk and the
/// obj-literal method-field walk: `let f = __closure_N` (or a
/// `Closure{fn_name}` value) names the lifted FnDecl that carries
/// the defaults.
/// A literal field holding a synthetic fn, under its identifier
/// name. A key that is not an identifier string is never reached
/// through `o.m(...)`, so it has no method defaults to merge.
fn named_method<'a>(ast: &Ast, (f, e): &'a (PropKey, ExprId)) -> Option<(&'a str, String)> {
    Some((f.as_str()?, synthetic_fn_ident(ast.get_expr(*e))?))
}

fn synthetic_fn_ident(e: &Expr) -> Option<String> {
    match e {
        Expr::Ident(n) if n.starts_with("__closure_") || n.starts_with("__genexpr_") => {
            Some(n.clone())
        }
        Expr::Closure { fn_name, .. } => Some(fn_name.clone()),
        _ => None,
    }
}

/// One call's §10.2.11 default bindings: substitute a literal
/// `undefined` actual with the position's default (step 26 binds the
/// default for an explicit `undefined` exactly as for a missing
/// argument — `f(undefined)` on `f(x: number = 5)` is 5, and the
/// typed direct lane was rejecting it at the checker), then pad the
/// missing tail. A slot with NO default in that tail is filled with a
/// fresh `undefined` literal — that IS what the language binds there
/// (step 26 again), and stopping at it used to abandon every default
/// BEHIND it: `m(x, y = 5)` called `m()` reached the arity gate
/// unpadded. Nothing else can fill those: a method param carrying a
/// default is annotated from it (`infer_default_param_anns`), which
/// puts it out of reach of both the callee-side guard (that lane
/// wants an `any` slot) and `t28_pad` (a typed slot cannot hold
/// undefined). Runtime-undefined actuals (an `any` value) are the
/// lowering's or_default lane, not this walk — a literal is the only
/// spelling the AST can prove. The positions of `call` whose written
/// `undefined` took the default go to `Ast::default_undefined_slots`.
fn defaulted_args(
    ast: &mut Ast,
    call: ExprId,
    args: &[ExprId],
    defaults: &[Option<ExprId>],
) -> Option<Vec<ExprId>> {
    let mut new_args = args.to_vec();
    let mut subst = Vec::new();
    for (i, (slot, dflt)) in new_args.iter_mut().zip(defaults).enumerate() {
        if let Some(default_eid) = dflt
            && matches!(ast.get_expr(*slot), Expr::Ident(n) if n == "undefined")
        {
            *slot = *default_eid;
            subst.push(i);
        }
    }
    let padded = args.len() < defaults.len();
    for default in &defaults[args.len().min(defaults.len())..] {
        match *default {
            Some(default_eid) => new_args.push(default_eid),
            // A fresh literal per hole, not one shared node: the
            // materialize pass mints its pad value the same way, and
            // a shared ident would let one site's later rewrite reach
            // every other site.
            None => {
                let undef = ast.add_expr(Expr::Ident("undefined".into()));
                // Marked as a hole: a type parameter it lands on
                // is pinned `Any`, the answer the checker's own
                // T-28 lane already gives for an absent argument
                // (doc on `Ast::arity_hole_args`).
                ast.arity_hole_args.insert(undef);
                new_args.push(undef);
            }
        }
    }
    let substituted = !subst.is_empty();
    if substituted {
        ast.default_undefined_slots.insert(call, subst);
    }
    (substituted || padded).then_some(new_args)
}

/// The class-method entries of `fn_defaults` by name, a generator
/// machine's (`__Gen%*`) excluded: its `next(__yield_arg)` would pad
/// every unresolvable `x.next()` to one argument. Owners that agree
/// serve the first one's default nodes, so the order is the name's.
fn class_method_defaults(
    fn_defaults: &HashMap<String, Vec<Option<ExprId>>>,
) -> Vec<(&String, &Vec<Option<ExprId>>)> {
    let mut rows: Vec<_> = (fn_defaults.iter())
        .filter(|(f, _)| {
            !(f.strip_prefix("__cm_"))
                .is_some_and(|m| m.starts_with(super::desugar_names::GEN_CLASS))
        })
        .collect();
    rows.sort();
    rows
}

/// RFC 20260714-t262-top-clusters 刀 1a — obj-literal method fields
/// (`{ m(x = 5) {} }` lifts to a Closure-valued field) join the
/// Member-callee padding table by field name: `o.m()` has no
/// FnDecl-named call site, and the field-closure dispatch never fires
/// call-site defaults. Same merge rule as the `__cm_` grouping.
fn merge_objlit_method_defaults(
    ast: &Ast,
    fn_defaults: &HashMap<String, Vec<Option<ExprId>>>,
    method_defaults: &mut HashMap<String, Vec<Option<ExprId>>>,
    method_conflict: &mut HashSet<String>,
) {
    for e in &ast.exprs {
        let Expr::ObjectLit { fields } = e else {
            continue;
        };
        for (fname, target) in fields.iter().filter_map(|p| named_method(ast, p)) {
            let Some(defaults) = fn_defaults.get(&target) else {
                continue;
            };
            merge_method_defaults(
                ast,
                fname,
                defaults.clone(),
                method_defaults,
                method_conflict,
            );
        }
    }
}

pub fn apply_default_args(ast: &mut Ast) {
    let fn_defaults = super::apply_args_table::collect_default_tables(ast);
    // Sibling-shape Member calls (`obj.method(args)`) survive desugar
    // when the method name is shared by unrelated classes (I.1). For
    // those, look up class-method FnDecls named `__cm_<C>__<method>`
    // and group by `<method>`. If every owner of `<method>` has the
    // same defaults shape (length + which positions have defaults),
    // we can apply them to the bare `obj.method(args)` call site
    // without knowing the receiver's static type.
    let mut method_defaults: HashMap<String, Vec<Option<ExprId>>> = HashMap::new();
    let mut method_conflict = unservable_method_names(ast);
    for (fname, defaults) in class_method_defaults(&fn_defaults) {
        let Some(rest) = fname.strip_prefix("__cm_") else {
            continue;
        };
        // Use rfind: the class name itself may contain `__` (e.g.
        // `__Gen%count3`), so the method-name boundary is the LAST `__`.
        let Some(idx) = rest.rfind("__") else {
            continue;
        };
        let mname = &rest[idx + 2..];
        // The first param of __cm_C__M is __this (no default). Skip it
        // when comparing — the Member-call path doesn't pass __this
        // explicitly.
        if defaults.is_empty() {
            continue;
        }
        merge_method_defaults(
            ast,
            mname,
            defaults[1..].to_vec(),
            &mut method_defaults,
            &mut method_conflict,
        );
    }
    merge_objlit_method_defaults(
        ast,
        &fn_defaults,
        &mut method_defaults,
        &mut method_conflict,
    );

    // Alias map: `let f = __closure_N` (or `Closure{fn_name:__closure_N}`)
    // means a call to `f(...)` should adopt `__closure_N`'s defaults.
    // Without this, arrow fns with default params silently lose them at the
    // call site since the FnDecl is keyed by the synthetic closure name.
    // Hoisted generator expressions (`__genexpr_N`, RFC 20260713) join
    // via both binding shapes — `let f = <genexpr>` and the test262
    // staple `var f; f = function*(...) {...}` (top-level assign).
    let mut let_alias: HashMap<String, String> = HashMap::new();
    for s in &ast.stmts {
        match s {
            Stmt::LetDecl { name, init, .. } => {
                if let Some(t) = synthetic_fn_ident(ast.get_expr(*init)) {
                    let_alias.insert(name.clone(), t);
                }
            }
            Stmt::Expr(eid) => {
                if let Expr::Assign { target, value } = ast.get_expr(*eid)
                    && let Expr::Ident(name) = ast.get_expr(*target)
                    && let Some(t) = synthetic_fn_ident(ast.get_expr(*value))
                {
                    let_alias.insert(name.clone(), t);
                }
            }
            _ => {}
        }
    }

    // Receiver-precise suppression for the Member arm below: the
    // name-keyed `method_defaults` table pads EVERY `x.m()` site, so
    // a receiver whose OWN `m` has no defaults was handed another
    // owner's default where the language gives undefined (probe:
    // `const b = {m(x: any){}}; b.m()` padded with an unrelated
    // `m(x = 5)`'s 5). When the receiver is an Ident bound to an
    // ObjectLit, resolve against the object's own field first; the
    // name-keyed table only serves unresolvable receivers.
    let mut binding_counts: HashMap<String, usize> = HashMap::new();
    let mut objlit_inits: HashMap<String, HashMap<String, Option<String>>> = HashMap::new();
    let mut class_inits: HashMap<String, String> = HashMap::new();
    // Thin factories first — the walk below asks what a `let`'s
    // initializer constructs, and `const it = g()` can only be
    // answered once `g` is known to hand back a `__Gen%g`.
    let factories = super::apply_args_recv::collect_factory_classes(ast);
    super::apply_args_recv::collect_objlit_recv_fields(
        ast,
        &ast.stmts,
        &synthetic_fn_ident,
        &factories,
        &mut binding_counts,
        &mut objlit_inits,
        &mut class_inits,
    );
    // A name enters the map only when it is bound exactly once
    // program-wide, that binding is an ObjectLit, and it is never
    // reassigned — own-field resolution is provably sound there.
    // Everything else (multi-bound / reassigned / non-ObjectLit)
    // keeps the pre-existing name-keyed behavior: test262-style
    // programs rebind short names like `obj` constantly, and
    // suppressing those pads regressed a sweep by -30 (the callee
    // has no body-side default lane to fall back on).
    let mut recv_fields: HashMap<String, HashMap<String, Option<String>>> = HashMap::new();
    for (name, fields) in objlit_inits {
        if binding_counts.get(&name) == Some(&1) {
            recv_fields.insert(name, fields);
        }
    }
    // A class-instance receiver earns the same trust on the same
    // terms: bound exactly once program-wide and never reassigned.
    let mut recv_class: HashMap<String, String> = HashMap::new();
    for (name, class) in class_inits {
        if binding_counts.get(&name) == Some(&1) {
            recv_class.insert(name, class);
        }
    }
    for e in &ast.exprs {
        if let Expr::Assign { target, .. } = e
            && let Expr::Ident(nm) = ast.get_expr(*target)
        {
            recv_fields.remove(nm);
            recv_class.remove(nm);
        }
    }

    if fn_defaults.is_empty() && method_defaults.is_empty() {
        return;
    }
    // the member-call shape a by-name `__cm_` rewrite keeps aside is
    // only used once the checker finds the receiver is no instance of
    // that class, and then the class's defaults are not the callee's
    let alts: HashSet<ExprId> = ast.speculative_cm_rewrites.values().copied().collect();
    let n = ast.exprs.len();
    for i in 0..n {
        if alts.contains(&ExprId(i as u32)) {
            continue;
        }
        if let Expr::Call { callee, args } = &ast.exprs[i] {
            // A call carrying a spread arg has an unknown runtime arg
            // count — padding it would push the spread out of trailing
            // position and starve `apply_spread_args`, which handles
            // the defaulted slots itself (ternary length probes).
            if args
                .iter()
                .any(|a| matches!(ast.get_expr(*a), Expr::Spread { .. }))
            {
                continue;
            }
            let callee = *callee;
            // Pick defaults: prefer Ident match, fall back to Member
            // (sibling-shape) lookup.
            let defaults: Vec<Option<ExprId>> = match ast.get_expr(callee).clone() {
                Expr::Ident(name) => match fn_defaults.get(&name) {
                    Some(d) => d.clone(),
                    None => match let_alias.get(&name).and_then(|a| fn_defaults.get(a)) {
                        Some(d) => d.clone(),
                        None => continue,
                    },
                },
                // Receiver-precise gate — see `member_call_defaults`
                // for the three sources and why the receiver's own
                // class outranks the name-keyed table.
                Expr::Member { obj, name } => {
                    match super::apply_args_recv::member_call_defaults(
                        ast,
                        obj,
                        &name,
                        &recv_fields,
                        &recv_class,
                        &factories,
                        &fn_defaults,
                        &method_defaults,
                    ) {
                        Some(d) => d,
                        None => continue,
                    }
                }
                _ => continue,
            };
            let args = match &ast.exprs[i] {
                Expr::Call { args, .. } => args.clone(),
                _ => unreachable!(),
            };
            if let Some(new_args) = defaulted_args(ast, ExprId(i as u32), &args, &defaults) {
                // Keep the source-written count: the hidden argc slot
                // the head-less tier fills reads the arg list, which
                // this rewrite is about to lengthen (see the field
                // doc on `Ast::default_padded_argc`).
                ast.default_padded_argc.insert(ExprId(i as u32), args.len());
                ast.exprs[i] = Expr::Call {
                    callee,
                    args: new_args,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Param;
    use super::*;

    fn fnd(name: &str, params: Vec<Param>) -> Stmt {
        Stmt::FnDecl {
            name: name.into(),
            type_params: Vec::new(),
            params,
            return_type: None,
            body: Vec::new(),
            is_generator: false,
            span: crate::lexer::Span { start: 0, end: 0 },
        }
    }

    fn p(name: &str, is_rest: bool) -> Param {
        Param {
            name: name.into(),
            type_ann: None,
            default: None,
            is_rest,
        }
    }

    fn ast_of(stmts: Vec<Stmt>) -> Ast {
        Ast {
            stmts,
            ..Ast::default()
        }
    }

    #[test]
    fn a_variadic_row_refuses_the_name() {
        let ast = ast_of(vec![fnd(
            "__cm_A__f",
            vec![p("__this", false), p("x", false), p("r", true)],
        )]);
        assert!(unservable_method_names(&ast).contains("f"));
    }

    #[test]
    fn a_fixed_row_leaves_the_name_alone() {
        let ast = ast_of(vec![fnd(
            "__cm_A__f",
            vec![p("__this", false), p("x", false), p("y", false)],
        )]);
        assert!(unservable_method_names(&ast).is_empty());
    }

    #[test]
    fn a_same_shape_row_with_no_default_refuses_the_name() {
        let ast = ast_of(vec![
            fnd(
                "__cm_A__m",
                vec![p("__this", false), p("x", false), pd("y", Some(ExprId(0)))],
            ),
            fnd(
                "__cm_B__m",
                vec![p("__this", false), p("x", false), p("y", false)],
            ),
        ]);
        assert!(unservable_method_names(&ast).contains("m"));
    }

    #[test]
    fn a_different_shape_row_with_no_default_leaves_the_name_alone() {
        // `class It { next() {} }` beside a desugared generator: a
        // different arity is a different method, and evicting `next`
        // would unpad every `it.next()`.
        let ast = ast_of(vec![
            fnd(
                "__cm___Gen%g__next",
                vec![p("__this", false), pd("__yield_arg", Some(ExprId(0)))],
            ),
            fnd("__cm_It__next", vec![p("__this", false)]),
        ]);
        assert!(unservable_method_names(&ast).is_empty());
    }

    #[test]
    fn the_method_boundary_is_the_last_double_underscore() {
        // a class name may itself contain `__` (`__Gen%count3`)
        let ast = ast_of(vec![fnd(
            "__cm___Gen%count3__next",
            vec![p("__this", false), p("r", true)],
        )]);
        let names = unservable_method_names(&ast);
        assert!(names.contains("next"), "{names:?}");
    }

    fn pd(name: &str, default: Option<ExprId>) -> Param {
        Param {
            name: name.into(),
            type_ann: None,
            default,
            is_rest: false,
        }
    }

    #[test]
    fn a_hole_before_a_default_is_filled_not_abandoned() {
        let mut ast = ast_of(vec![]);
        let five = ast.add_expr(Expr::Number(5.0));
        let got = defaulted_args(&mut ast, ExprId(0), &[], &[None, Some(five)]).expect("padded");
        assert_eq!(got.len(), 2);
        assert!(matches!(ast.get_expr(got[0]), Expr::Ident(n) if n == "undefined"));
        assert_eq!(got[1], five);
    }

    #[test]
    fn a_hole_is_marked_but_a_padded_default_is_not() {
        let mut ast = ast_of(vec![]);
        let five = ast.add_expr(Expr::Number(5.0));
        let got = defaulted_args(&mut ast, ExprId(0), &[], &[None, Some(five)]).expect("padded");
        assert!(ast.arity_hole_args.contains(&got[0]));
        assert!(!ast.arity_hole_args.contains(&got[1]));
    }

    #[test]
    fn every_hole_gets_its_own_undefined() {
        let mut ast = ast_of(vec![]);
        let five = ast.add_expr(Expr::Number(5.0));
        let got =
            defaulted_args(&mut ast, ExprId(0), &[], &[None, None, Some(five)]).expect("padded");
        assert_ne!(got[0], got[1]);
    }

    #[test]
    fn a_written_undefined_slot_is_recorded() {
        let mut ast = ast_of(vec![]);
        let five = ast.add_expr(Expr::Number(5.0));
        let one = ast.add_expr(Expr::Number(1.0));
        let undef = ast.add_expr(Expr::Ident("undefined".into()));
        let got = defaulted_args(&mut ast, ExprId(7), &[one, undef], &[None, Some(five)]);
        assert_eq!(got.expect("substituted")[1], five);
        assert_eq!(ast.default_undefined_slots.get(&ExprId(7)), Some(&vec![1]));
    }

    #[test]
    fn a_call_that_fills_every_slot_is_left_alone() {
        let mut ast = ast_of(vec![]);
        let five = ast.add_expr(Expr::Number(5.0));
        let one = ast.add_expr(Expr::Number(1.0));
        assert!(defaulted_args(&mut ast, ExprId(0), &[one, one], &[None, Some(five)]).is_none());
    }

    #[test]
    fn a_plain_variadic_function_is_not_a_method_name() {
        let ast = ast_of(vec![fnd("g", vec![p("x", false), p("r", true)])]);
        assert!(unservable_method_names(&ast).is_empty());
    }
}
