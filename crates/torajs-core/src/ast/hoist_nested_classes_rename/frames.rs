//! One function frame of the α-rename: its parameter defaults as well as
//! its body. A default is evaluated in the function's own parameter scope
//! (§10.2.11), which sees the scope the function is written in, so a
//! renamed outer name read there is renamed with the body's reads. A
//! parameter spelled like the old name binds it for every default and
//! for the body, and the frame is left alone.

use super::super::{Ast, Expr, ExprId, Param, Stmt};
use super::{rename_in_expr, rename_in_stmts};

pub(super) fn rename_in_fn(
    ast: &mut Ast,
    params: &[Param],
    body: &mut [Stmt],
    old: &str,
    new: &str,
) {
    rename_in_frame(ast, params, [body], old, new);
}

/// [`rename_in_fn`] for a body that comes in pieces: the statements of
/// a constructor around the field initializers spliced into it.
pub(super) fn rename_in_frame<const N: usize>(
    ast: &mut Ast,
    params: &[Param],
    body: [&mut [Stmt]; N],
    old: &str,
    new: &str,
) {
    if params.iter().any(|p| p.name == old) {
        return;
    }
    for d in params.iter().filter_map(|p| p.default) {
        rename_in_expr(ast, d, old, new);
    }
    for part in body {
        rename_in_stmts(ast, part, old, new);
    }
}

/// [`rename_in_fn`] for a function value in the arena: its params and
/// body are taken out while the walk runs, so the arena borrow never
/// overlaps the recursion.
pub(super) fn rename_in_arrow(ast: &mut Ast, eid: ExprId, old: &str, new: &str) {
    let (params, mut body) = match &mut ast.exprs[eid.0 as usize] {
        Expr::ArrowFn { params, body, .. } => (std::mem::take(params), std::mem::take(body)),
        _ => unreachable!(),
    };
    rename_in_fn(ast, &params, &mut body, old, new);
    if let Expr::ArrowFn {
        params: p, body: b, ..
    } = &mut ast.exprs[eid.0 as usize]
    {
        *p = params;
        *b = body;
    }
}
