//! The `const` aliases a function-value choice may read through
//! (`const fp: F = inc; c ? fp : g`): a name the frame binds once, by a
//! `const`, holds its initializer's pointer.

use crate::ast::{ExprId, Stmt};
use crate::ssa_lower::LowerCtx;

/// Marks a `const` alias `leaves_in` is following on its call stack,
/// so a self-referring initializer ends; no function name holds it.
pub(super) const ALIAS: &str = "#";

/// The body of the function whose bindings the frame holds: the callee
/// `stack` last entered, else the function being lowered.
pub(super) fn frame_body<'a>(ctx: &LowerCtx<'a>, stack: &[String]) -> Option<&'a [Stmt]> {
    let callee = stack.iter().rev().find(|s| !s.starts_with(ALIAS));
    let name = callee.map_or(ctx.f.name.as_str(), String::as_str);
    crate::ast::toplevel_stmts_flat(ctx.ast)
        .into_iter()
        .find_map(|s| match s {
            Stmt::FnDecl { name: n, body, .. } if n == name => Some(body.as_slice()),
            _ => None,
        })
}

/// The initializer of `n` when `body` binds that name exactly once, by
/// a `const`: every read of `n` in the body that reaches a local
/// reaches it, and it never changes. A binding of the name anywhere
/// else in the body (a nested function's, a block's) leaves it open.
pub(super) fn const_alias_init(body: &[Stmt], n: &str) -> Option<ExprId> {
    let mut stack: Vec<&Stmt> = body.iter().collect();
    let mut found: Option<ExprId> = None;
    let mut binds = 0;
    while let Some(s) = stack.pop() {
        match s {
            Stmt::LetDecl {
                mutable,
                name,
                init,
                ..
            } if name == n => {
                binds += 1;
                found = (!*mutable).then_some(*init);
            }
            Stmt::FnDecl { name, params, .. }
                if name == n || params.iter().any(|p| p.name == n) =>
            {
                binds += 2
            }
            Stmt::ClassDecl { name, .. } if name == n => binds += 2,
            Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. }
                if var_name == n =>
            {
                binds += 2
            }
            Stmt::Try {
                catch_param: Some(c),
                ..
            } if c == n => binds += 2,
            _ => {}
        }
        crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
    }
    found.filter(|_| binds == 1)
}
