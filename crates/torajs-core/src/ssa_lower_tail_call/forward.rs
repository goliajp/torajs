//! The defaulted parameters a tail call can pass on as they are.
//!
//! A parameter the body writes is an owned local, released with the
//! frame's other locals before a tail call leaves, so a tail call
//! cannot pass on what it holds (`slots::needs_no_release`). A write
//! that only stores an immediate or a string literal, as the guard a
//! literal default lowers to does (`if (p === undefined) p = 0`),
//! leaves the slot holding either that value, which no release frees
//! (a string literal is a static cell), or the caller's value, which
//! the caller still holds: the release before the call drops the
//! stake the body took on entry and nothing else.

use crate::ast::{Expr, ExprId, Stmt};
use crate::ssa_lower::LowerCtx;

/// In a body that can make tail calls (an `any`-returning one), note
/// every `any` parameter whose only writes are top-level
/// `if (…) p = <immediate | string literal>` guards as one a tail
/// call passes on.
pub(super) fn note_defaulted_params(ctx: &mut LowerCtx<'_>, body: &[Stmt]) {
    if ctx.f.ret != crate::ssa::Type::Any {
        return;
    }
    let ast = ctx.ast;
    let guarded: Vec<&str> = body
        .iter()
        .filter_map(|s| immediate_guard(ast, s))
        .collect();
    if guarded.is_empty() {
        return;
    }
    let mut scan = crate::ssa_lower_closure_captures::ClosureScan::default();
    for s in body {
        crate::ssa_lower_closure_captures::collect_closure_captures_in_stmt(ast, s, &mut scan);
    }
    let rest = body.iter().filter(|s| immediate_guard(ast, s).is_none());
    let mut written =
        crate::ssa_lower_closure_captures::collect_assigned_names_scoped(ast, rest, &scan.fn_names);
    // a guard's own condition may write the parameter too (`if ((p = {}) === null) p = 0`)
    for s in body {
        if let Stmt::If { cond, .. } = s
            && immediate_guard(ast, s).is_some()
        {
            written.extend(crate::ssa_lower_closure_captures::expr_assigned_names(
                ast, *cond,
            ));
        }
    }
    for p in guarded {
        if written.contains(p) || scan.captures.contains(p) {
            continue;
        }
        let Some(info) = ctx.locals.get(p) else {
            continue;
        };
        if info.ty == crate::ssa::Type::Any && !info.boxed && !info.borrowed {
            let slot = info.slot;
            ctx.temps.tail.params.insert(slot);
        }
    }
}

/// The name `s` writes when it is `if (…) p = <immediate | string
/// literal>` with no else branch.
fn immediate_guard<'a>(ast: &'a crate::ast::Ast, s: &Stmt) -> Option<&'a str> {
    let Stmt::If {
        then_branch,
        else_branch: None,
        ..
    } = s
    else {
        return None;
    };
    let Stmt::Expr(e) = then_branch.as_ref() else {
        return None;
    };
    let Expr::Assign { target, value } = ast.get_expr(*e) else {
        return None;
    };
    let Expr::Ident(p) = ast.get_expr(*target) else {
        return None;
    };
    never_released(ast, *value).then_some(p.as_str())
}

fn never_released(ast: &crate::ast::Ast, e: ExprId) -> bool {
    matches!(
        ast.get_expr(e),
        Expr::Number(_) | Expr::Bool(_) | Expr::Null | Expr::String(_)
    )
}
