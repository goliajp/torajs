//! `xs[i].push(v)` and the other receivers whose value is the array
//! cell itself. Moved out of [`super`].

use super::push_onto;
use crate::ast::{Expr, ExprId};
use crate::ssa::{Operand, Type};
use crate::ssa_lower::{LowerCtx, push_recv_hold};

/// (c) `xs[i].push(v)` — index-read receiver (chunk 697). B1 fixed
/// the arr cell across grow (the data pointer indirection absorbs
/// realloc), so the borrowed elem read IS the receiver and no
/// outer-slot write-back exists to miss — the historical "no place
/// to store a possibly-realloc'd pointer" rejection is moot.
///
/// A comma or cast receiver whose value is a borrowed place (`(0, xs).push(v)`,
/// `(xs as any[]).push(v)`, the dead-zone guard `flag_closure_tdz` wraps a
/// closure's read in) rides the same arm for the same reason: its value is the cell.
pub(super) fn try_lower_index(
    ctx: &mut LowerCtx<'_>,
    recv_id: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let mut tail = recv_id;
    while let Expr::Sequence { right: t, .. } | Expr::As { expr: t, .. } = ctx.ast.get_expr(tail) {
        tail = *t;
    }
    let borrowed_comma = tail != recv_id
        && matches!(
            ctx.ast.get_expr(tail),
            Expr::Ident(_) | Expr::Member { .. } | Expr::Index { .. }
        );
    // An owned temporary array (`[1, 2].push(3)`, `mk().push(v)`) is
    // the same cell-is-the-receiver story, released after the push.
    let owned_temp = ctx.expr_owned_shape(recv_id)
        && matches!(
            ctx.expr_types.get(&recv_id),
            Some(crate::check::Type::Array(_))
        );
    if !borrowed_comma && !owned_temp && !matches!(ctx.ast.get_expr(recv_id), Expr::Index { .. }) {
        return None;
    }
    let recv_val = ctx.lower_expr(recv_id);
    let recv_ty = ctx.operand_ty(&recv_val);
    let arr_id = match recv_ty {
        Type::Arr(id) => id,
        _ => return None,
    };
    let tok = ctx.park_owned_temp(recv_id, &recv_val);
    // a borrowed element or place may be overwritten by the argument
    let hold = match owned_temp {
        true => None,
        false => push_recv_hold::hold_place(ctx, args[0], recv_val),
    };
    let elem_ty = ctx.arr_layouts[arr_id.0 as usize];
    let n = push_onto(ctx, recv_val, args[0], elem_ty, recv_ty);
    push_recv_hold::release(ctx, hold);
    ctx.unpark_owned_temp(tok);
    ctx.release_owned_temp(recv_id, &recv_val);
    Some(n)
}
