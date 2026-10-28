//! The `const` aliases a function-value choice may read through
//! (`const fp: F = inc; c ? fp : g`): a name the frame binds once, by a
//! `const`, holds its initializer's pointer.

use crate::ast::Stmt;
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
