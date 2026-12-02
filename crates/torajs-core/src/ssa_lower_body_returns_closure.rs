//! AST predicate — does a fn body directly return an `Expr::Closure`
//! (either as a literal or via a local bound to a Closure expression)?
//!
//! Used by `effective_ret_ty` in `ssa_lower.rs` to upgrade a declared
//! `(y) => R` return type from `Type::FnSig(sig)` to
//! `Type::Closure(sig)` when the body actually constructs a capturing
//! arrow — without this upgrade the caller's slot is FnSig but the
//! runtime value is a Closure env pointer, and dispatching via the
//! FnSig path interprets the env pointer as a raw fn address → SIGBUS.
//! Detected pattern is the direct-return case; returning a closure
//! stored deeper than a single local binding is not yet handled.
//!
//! Extracted from `ssa_lower.rs` so that file stays on the known-debt
//! "only-shrinks" trajectory.

use std::collections::HashSet;

use crate::ast::{Ast, Expr, Stmt, type_ann::kw};

mod captured;

pub(crate) use captured::cell_capture_rets;

/// Does the fn `name` return a binding holding a cell: an `any`
/// binding of its own ([`body_returns_any_binding`]), or a capture
/// that holds one where the closure is created (`captured`)? Such a
/// return takes the closure repr (`effective_ret_ty`) and may hand
/// back the undefined sentinel, so the nullish guards ask exactly this
/// question too.
pub(crate) fn body_returns_cell_binding(
    ast: &Ast,
    widths: &crate::num_width::WidthTable,
    name: &str,
    params: &[crate::ast::Param],
    body: &[Stmt],
) -> bool {
    body_returns_any_binding(ast, params, body)
        || (captured::may_return_capture(ast, params, body)
            && widths.returns_cell_capture(ast, name))
}

/// 398-11 — does the body return an Ident DECLARED `any` (a param or
/// a local)? The fact this leans on is the one rotation 357's
/// let-decl lane already ships: an Any box only ever carries the
/// CELL shape of a callable, so a fn-typed declared return over an
/// `any`-typed return expression means the runtime value is a
/// closure cell — upgrading the slot to `Closure(sig)` routes
/// callers down the env-first ABI instead of interpreting the box as
/// a raw fn address (SIGBUS, `function take(f: any): (a) => R {
/// return f }`). Safe NOW and not at the first attempt because the
/// upgraded value's calls land in the typed indirect lanes, which
/// run behind the runtime FLAG_CLOSURE_RECV_FIRST gate
/// (`ssa_lower_call_recv_gate`) — the promoted-closure-through-any
/// shape that made the first cut a measured silent wrong
/// (`object16384`) now shifts argv like every any-lane path.
pub(crate) fn body_returns_any_binding(
    ast: &Ast,
    params: &[crate::ast::Param],
    body: &[Stmt],
) -> bool {
    let mut any_names: HashSet<String> = params
        .iter()
        .filter(|p| p.type_ann.as_deref() == Some(kw::ANY))
        .map(|p| p.name.clone())
        .collect();
    collect_any_locals(body, &mut any_names);
    // `stmt_returns_closure`'s Ident arm is exactly the membership
    // test; its Closure-literal arm answering true here is harmless
    // (that body upgrades through `body_returns_closure` regardless).
    body.iter()
        .any(|s| stmt_returns_closure(ast, s, &any_names))
}

fn collect_any_locals(body: &[Stmt], out: &mut HashSet<String>) {
    for s in body {
        if let Stmt::LetDecl {
            name,
            type_ann: Some(t),
            ..
        } = s
            && t == kw::ANY
        {
            out.insert(name.clone());
        }
        crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |inner| {
            collect_any_locals(inner, out)
        });
    }
}

/// Does the body return the result of calling a top-level function
/// that itself returns a closure (`__forward_N` relaying `N()`)? The
/// relay's declared return is the target's, so it has to take the
/// same upgrade, or the value it hands on is read as a raw fn
/// address and the relay gets no boxed adapter.
pub(crate) fn body_relays_closure(ast: &Ast, body: &[Stmt]) -> bool {
    let [Stmt::Return(Some(eid))] = body else {
        return false;
    };
    let Expr::Call { callee, .. } = ast.get_expr(*eid) else {
        return false;
    };
    let Expr::Ident(target) = ast.get_expr(*callee) else {
        return false;
    };
    ast.stmts.iter().any(|s| {
        matches!(s, Stmt::FnDecl { name, params, body, .. }
            if name == target
                && !params.first().is_some_and(|p| p.name == "__env")
                && body_returns_closure(ast, body))
    })
}

pub(crate) fn body_returns_closure(ast: &Ast, body: &[Stmt]) -> bool {
    let mut closure_locals: HashSet<String> = HashSet::new();
    // Chunk 522 — top-level closure bindings count too: a lifted
    // arrow returning a CAPTURED closure local (`const g = (x) =>
    // ...; const h = () => g;`) has no body-local `let g`, so the
    // body-only collection missed it and the ret slot stayed FnSig
    // for a Closure value (SIGBUS via the raw-fn dispatch). A
    // body-local non-closure shadow re-inserting the name is
    // harmless — the upgrade only fires when the parsed ret is
    // already fn-shaped, and a FnSig-valued return under a Closure
    // ret is forwarder-wrapped by the Return arm.
    for s in &ast.stmts {
        if let Stmt::LetDecl { name, init, .. } = s
            && matches!(ast.get_expr(*init), Expr::Closure { .. })
        {
            closure_locals.insert(name.clone());
        }
    }
    collect_closure_locals(ast, body, &mut closure_locals);
    body.iter()
        .any(|s| stmt_returns_closure(ast, s, &closure_locals))
}

fn collect_closure_locals(ast: &Ast, body: &[Stmt], out: &mut HashSet<String>) {
    for s in body {
        match s {
            Stmt::LetDecl { name, init, .. } => {
                if matches!(ast.get_expr(*init), Expr::Closure { .. }) {
                    out.insert(name.clone());
                }
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_closure_locals(ast, std::slice::from_ref(then_branch), out);
                if let Some(eb) = else_branch {
                    collect_closure_locals(ast, std::slice::from_ref(eb), out);
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => {
                collect_closure_locals(ast, std::slice::from_ref(body), out);
            }
            Stmt::Labeled { body, .. } => {
                collect_closure_locals(ast, std::slice::from_ref(body), out);
            }
            Stmt::DoWhile { body, .. } => {
                collect_closure_locals(ast, std::slice::from_ref(body), out);
            }
            Stmt::Block(stmts) | Stmt::Multi(stmts) => {
                collect_closure_locals(ast, stmts, out);
            }
            Stmt::Try {
                body,
                catch_body,
                finally_body,
                ..
            } => {
                collect_closure_locals(ast, body, out);
                collect_closure_locals(ast, catch_body, out);
                if let Some(fb) = finally_body {
                    collect_closure_locals(ast, fb, out);
                }
            }
            Stmt::Switch { cases, default, .. } => {
                for c in cases {
                    collect_closure_locals(ast, &c.body, out);
                }
                if let Some(db) = default {
                    collect_closure_locals(ast, db, out);
                }
            }
            _ => {}
        }
    }
}

fn stmt_returns_closure(ast: &Ast, s: &Stmt, closure_locals: &HashSet<String>) -> bool {
    match s {
        Stmt::Return(Some(eid)) => match ast.get_expr(*eid) {
            Expr::Closure { .. } => true,
            Expr::Ident(name) => closure_locals.contains(name),
            _ => false,
        },
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            stmt_returns_closure(ast, then_branch, closure_locals)
                || else_branch
                    .as_ref()
                    .map(|e| stmt_returns_closure(ast, e, closure_locals))
                    .unwrap_or(false)
        }
        Stmt::While { body, .. } | Stmt::For { body, .. } => {
            stmt_returns_closure(ast, body, closure_locals)
        }
        Stmt::Labeled { body, .. } => stmt_returns_closure(ast, body, closure_locals),
        Stmt::Block(stmts) | Stmt::Multi(stmts) => stmts
            .iter()
            .any(|s| stmt_returns_closure(ast, s, closure_locals)),
        Stmt::Try {
            body,
            catch_body,
            finally_body,
            ..
        } => {
            body.iter()
                .any(|s| stmt_returns_closure(ast, s, closure_locals))
                || catch_body
                    .iter()
                    .any(|s| stmt_returns_closure(ast, s, closure_locals))
                || finally_body
                    .as_ref()
                    .map(|fb| {
                        fb.iter()
                            .any(|s| stmt_returns_closure(ast, s, closure_locals))
                    })
                    .unwrap_or(false)
        }
        _ => false,
    }
}
