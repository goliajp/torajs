//! §15.5.5 — a generator expression's body writing its own self-name
//! (rotation 635).
//!
//! The self-name is an immutable binding in the function's own env.
//! A write to it is a TypeError in strict code and silently ignored
//! in sloppy code; either way the RHS is evaluated first (§13.15.2
//! PutValue comes after GetValue of rref). For a written closure the
//! checker marks such a write and the assign lane throws at runtime
//! (`self_name_writes`). A generator expression's body cannot take
//! that lane: after the wrapper route the self-name is a factory
//! param the generator prep rewrites onto `this.<name>`, so the same
//! write would lower to a plain field store. This pass therefore
//! rewrites the write sites in the body BEFORE the prep sees them —
//! strict: `(rhs, throw)`; sloppy: `rhs` — which is what the
//! readonly-global lane does with a write to a non-writable global,
//! and it mints the same TypeError. A class body is strict code
//! (§11.2.2), so a write from a class inside a sloppy generator's
//! body takes the strict form.
//!
//! A nested function or arrow that rebinds the name (param, var,
//! let, function) owns the writes inside it; a block that declares
//! the name, and a `for` whose head does, owns the writes inside it.
//! Those are left alone.

use super::desugar_with::walk::{stmt_children_ref, stmt_exprs};
use super::{Ast, Expr, Stmt, UnaryOp};

mod scope_sites;

use scope_sites::{Site, collect_expr, collect_expr_fns_only, collect_stmt, collect_stmt_fns_only};
pub(super) use scope_sites::{ctor_field_inits, is_field_init, list_declares};

/// Rewrite every write to `sn` inside `body`; answers how many.
pub(crate) fn rewrite_self_name_writes(
    ast: &mut Ast,
    body: &[Stmt],
    sn: &str,
    strict: bool,
) -> usize {
    let mut sites: Vec<Site> = Vec::new();
    if !list_declares(body, sn) {
        for s in body {
            collect_stmt(ast, s, sn, &mut sites);
        }
    }
    apply_sites(ast, &sites, strict);
    sites.len()
}

/// Rewrite every write to the `const` `name` that sits INSIDE a
/// function of `stmts` — a declaration's body, a function
/// expression's, an arrow's — and every increment / decrement of it
/// at `stmts`' own level, and leave assignments at that level alone.
/// The const-write pass uses it: a write to a `const` is a runtime
/// TypeError (§9.1.1.1.5 SetMutableBinding on an immutable binding,
/// strict or sloppy); an assignment at the declaring level stays the
/// checker's, which marks it for the assign lane's throw. Answers how
/// many.
///
/// The binding is read before the throw: SetMutableBinding answers
/// a binding still in its dead zone with a ReferenceError (step 3)
/// before it reaches the immutable check, and `c++` takes GetValue
/// and ToNumeric of the binding before PutValue (§13.4.2.1).
pub(super) fn rewrite_writes_inside_functions(ast: &mut Ast, stmts: &[Stmt], name: &str) -> usize {
    // `stmts` is the list that DECLARES the name (the premise, not
    // a shadow), so no same-level declaration check here.
    let (mut sites, mut all) = (Vec::new(), Vec::new());
    for s in stmts {
        collect_stmt_fns_only(ast, s, name, &mut sites);
        collect_stmt(ast, s, name, &mut all);
    }
    apply_const_sites(ast, &with_level_updates(sites, all), name)
}

/// [`rewrite_writes_inside_functions`] for a `for` statement whose
/// head declares the `const` `name`: the head's scope covers the
/// test, the step and the body (§14.7.4.2).
pub(super) fn rewrite_writes_inside_functions_of_for(ast: &mut Ast, s: &Stmt, name: &str) -> usize {
    let (mut sites, mut all) = (Vec::new(), Vec::new());
    for e in stmt_exprs(s) {
        collect_expr_fns_only(ast, e, name, &mut sites);
        collect_expr(ast, e, name, &mut all);
    }
    for c in stmt_children_ref(s) {
        collect_stmt_fns_only(ast, c, name, &mut sites);
        collect_stmt(ast, c, name, &mut all);
    }
    apply_const_sites(ast, &with_level_updates(sites, all), name)
}

/// Every write to the `const` loop variable `name` in `body` (a `for`
/// head's test, step and body, or a `for`-of body): an update is
/// ToNumeric of the binding, then the TypeError. Answers how many.
pub(crate) fn rewrite_const_loop_writes(ast: &mut Ast, body: &[Stmt], name: &str) -> usize {
    let mut sites: Vec<Site> = Vec::new();
    if !list_declares(body, name) {
        for s in body {
            collect_stmt(ast, s, name, &mut sites);
        }
    }
    apply_const_sites(ast, &sites, name)
}

/// The writes from nested functions `fns`, and the increments /
/// decrements among the writes `all` the declaring level makes.
fn with_level_updates(mut fns: Vec<Site>, mut all: Vec<Site>) -> Vec<Site> {
    all.retain(|u| u.value.is_none() && !fns.iter().any(|f| f.eid == u.eid));
    fns.append(&mut all);
    fns
}

fn apply_const_sites(ast: &mut Ast, sites: &[Site], name: &str) -> usize {
    // a candidate's initialization at its import is the `const`'s own
    for site in sites {
        if ast.init_writes.contains(&site.eid) {
            continue;
        }
        let read = match site.value {
            Some(rhs) => {
                let ident = ast.add_expr(Expr::Ident(name.to_string()));
                ast.add_expr(Expr::Sequence {
                    left: rhs,
                    right: ident,
                })
            }
            // `-c` is ToNumeric (§13.5.5); `+c` is ToNumber, which
            // throws its own TypeError on a BigInt
            None => ast.add_expr(Expr::Unary {
                op: UnaryOp::Neg,
                expr: site.target,
            }),
        };
        let right = super::readonly_globals::mint_readonly_throw(ast);
        ast.exprs[site.eid.0 as usize] = Expr::Sequence { left: read, right };
    }
    sites.len()
}

fn apply_sites(ast: &mut Ast, sites: &[Site], strict: bool) {
    for site in sites {
        let i = site.eid.0 as usize;
        ast.exprs[i] = match (strict || site.in_class, site.value) {
            (true, Some(rhs)) => {
                let right = super::readonly_globals::mint_readonly_throw(ast);
                Expr::Sequence { left: rhs, right }
            }
            (true, None) => {
                let t = super::readonly_globals::mint_readonly_throw(ast);
                ast.exprs[t.0 as usize].clone()
            }
            (false, Some(rhs)) => ast.exprs[rhs.0 as usize].clone(),
            // `x++` on the function: ToNumeric of the cell, no store.
            (false, None) => Expr::Unary {
                op: UnaryOp::Plus,
                expr: site.target,
            },
        };
    }
}
