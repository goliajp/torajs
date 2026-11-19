//! ES NamedEvaluation binding-name recovery, keyed by the ExprId of
//! the value slot.
//!
//! An anonymous function definition takes its name from the syntactic
//! position it sits in — a declaration's binder (§8.6.2 / §14.3.1.2),
//! an assignment's Ident target (§13.15.2), an object-literal property
//! key (§13.2.5.5). The passes that erase those positions each need
//! the same answer:
//!
//! - `lift_arrow_fns` replaces the arrow with `Expr::Closure` and
//!   pass-2B recovers the name off the closure node (chunks 720 / 724
//!   / 792);
//! - `hoist_gen_fn_exprs` replaces the generator expression with an
//!   `Ident("__genexpr_N")` referring to a synthesized top-level decl,
//!   so by the time pass-2B walks, the position is gone entirely.
//!
//! Both read this one walk instead of keeping private copies. The map
//! is keyed by the ExprId of the value AFTER unwrapping `as` casts, so
//! a caller matches whatever node its own pass put there.
//!
//! Positions NOT covered (same set the closure path has always
//! missed, recorded rather than silently assumed): class-field
//! initializers (a unit class's public static fields excepted) and
//! `export default`.

use std::collections::HashMap;

use super::{Ast, BinOp, Expr, ExprId, Stmt};

/// Peel `expr as T` wrappers so the position maps onto the value node
/// itself.
fn unwrap_as(ast: &Ast, eid: ExprId) -> ExprId {
    match ast.get_expr(eid) {
        Expr::As { expr, .. } => unwrap_as(ast, *expr),
        _ => eid,
    }
}

/// The name the source wrote for a binding a pass renamed.
fn source_name(ast: &Ast, n: &str) -> String {
    ast.renamed_binding_display
        .get(n)
        .map_or_else(|| n.to_string(), String::clone)
}

/// `f = () => {}` names the anonymous rhs by the Ident target. A
/// chained `f = g = () => {}` names only the innermost assignment —
/// the outer rhs is an Assign expression, not an anonymous definition.
/// `x &&= f` / `x ||= f` / `x ??= f` parse into `x && (x = f)` /
/// `x || (x = f)` / `x ?? (x = f)`, so the assignment sits in the
/// short-circuit operand; a hand-written `x && (x = f)` names the same.
fn walk_assign(ast: &Ast, eid: ExprId, map: &mut HashMap<ExprId, String>) {
    match ast.get_expr(eid) {
        Expr::Assign { target, value } => {
            if let Expr::Ident(n) = ast.get_expr(*target)
                && !ast.paren_target_values.contains(value)
            {
                map.insert(unwrap_as(ast, *value), source_name(ast, n));
            }
            walk_assign(ast, *value, map);
        }
        Expr::BinOp {
            op: BinOp::LAnd | BinOp::LOr,
            right,
            ..
        } => walk_assign(ast, *right, map),
        Expr::Nullish { rhs, .. } => walk_assign(ast, *rhs, map),
        _ => {}
    }
}

fn walk(ast: &Ast, s: &Stmt, map: &mut HashMap<ExprId, String>) {
    match s {
        Stmt::LetDecl { name, init, .. } if !ast.paren_target_values.contains(init) => {
            map.insert(unwrap_as(ast, *init), source_name(ast, name));
        }
        Stmt::Expr(eid) => walk_assign(ast, *eid, map),
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            walk(ast, then_branch, map);
            if let Some(e) = else_branch {
                walk(ast, e, map);
            }
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::ForOfSplitIter { body, .. }
        | Stmt::ForOf { body, .. }
        | Stmt::Labeled { body, .. } => walk(ast, body, map),
        Stmt::For { init, body, .. } => {
            if let Some(i) = init {
                walk(ast, i, map);
            }
            walk(ast, body, map);
        }
        Stmt::Switch { cases, default, .. } => {
            for c in cases {
                for cs in &c.body {
                    walk(ast, cs, map);
                }
            }
            if let Some(d) = default {
                for ds in d {
                    walk(ast, ds, map);
                }
            }
        }
        Stmt::Try {
            body,
            catch_body,
            finally_body,
            ..
        } => {
            for bs in body.iter().chain(catch_body.iter()) {
                walk(ast, bs, map);
            }
            if let Some(f) = finally_body {
                for fs in f {
                    walk(ast, fs, map);
                }
            }
        }
        Stmt::Block(v) | Stmt::Multi(v) => {
            for bs in v {
                walk(ast, bs, map);
            }
        }
        Stmt::FnDecl { body, .. } => {
            for bs in body {
                walk(ast, bs, map);
            }
        }
        Stmt::ExportDecl { inner: Some(i), .. } => {
            walk(ast, i, map);
        }
        _ => {}
    }
}

/// Value-slot ExprId → the name that position gives an anonymous
/// function definition sitting in it.
///
/// Every declaration / assignment / property slot lands a row, not
/// only the fn-shaped ones: the caller filters by whatever node its
/// own pass recognises, which keeps this walk free of any one pass's
/// notion of "is a function value".
pub(crate) fn collect_named_eval_positions(ast: &Ast) -> HashMap<ExprId, String> {
    let mut map = HashMap::new();
    for s in &ast.stmts {
        walk(ast, s, &mut map);
    }
    // Chunk 792 — an object-literal field is reachable from call-arg /
    // element / nested-literal positions the statement walk never
    // descends into, so sweep the arena for them. A value node sits in
    // exactly one syntactic position, so the sweep never collides with
    // the walk above.
    for e in &ast.exprs {
        if let Expr::ObjectLit { fields } = e {
            for (fname, val) in fields {
                // 565-03 — a COMPUTED key gives no syntactic name: the
                // field's `__computed_<n>__` spelling is the parser's
                // sentinel, not something the user wrote, and handing
                // it to NamedEvaluation is what made `({ [k]() {} })[k]`
                // print `[Function: __computed_0__]`. §10.2.9 names
                // such a member after its RUNTIME key instead, which
                // only the definition point knows.
                if ast.objlit_computed_keys.contains_key(val) {
                    continue;
                }
                // §13.2.5.5 — `__proto__: v` sets [[Prototype]] and names
                // nothing; the own-property `__proto__` forms are the
                // ones the parser set aside
                if *fname == "__proto__" && !ast.objlit_shorthand_proto_exprs.contains(val) {
                    continue;
                }
                // Function names are `String` (557-02 C group): a key
                // with a lone surrogate leaves the function anonymous.
                if let Some(fname) = fname.as_str() {
                    // 566-01 — an accessor shorthand parses into a
                    // `__getter_<p>` / `__setter_<p>` FIELD, and that
                    // fold is tr's, not the user's. The name in the
                    // SOURCE is `<p>`, which is what the registry row
                    // is for (bun's inspect prints `[Function: gg]`);
                    // the §10.2.9 `"get <p>"` form is a different
                    // question, answered at the define point.
                    let plain = fname
                        .strip_prefix("__getter_")
                        .or_else(|| fname.strip_prefix("__setter_"))
                        .unwrap_or(fname);
                    map.insert(unwrap_as(ast, *val), plain.to_string());
                }
            }
        }
    }
    // §15.7.10 ClassFieldDefinitionEvaluation — every field initializer
    // is a NamedEvaluation by the field's name (a private field's is
    // its description, `#x`), which the parser recorded before the
    // class desugared. Overlaid last: the `__sf_<C>__<k>` slot or the
    // constructor store the initializer now sits in names nothing the
    // user wrote.
    for (init, name) in &ast.field_init_names {
        map.insert(unwrap_as(ast, *init), name.clone());
    }
    // a function an eval call evaluated to keeps the name its own
    // definition gave it, whatever position the call sits in
    for id in &ast.eval_result_exprs {
        map.remove(id);
    }
    map
}
