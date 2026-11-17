//! Web/runtime Member-access cluster pulled out of
//! [`crate::ssa_lower::lower_expr_inner`]'s `Expr::Member` god-arm
//! as chunk-60 of the decomp (chunks 1-59 = ... + Symbol.<wellknown>
//! singleton Member arm).
//!
//! The atomic Member lowerings:
//!
//! - **T-18.c (v0.5.0)** — `Bun.file(<path>).size`. The receiver
//!   shape is `Call{callee=Bun.file, args=[path]}`. We unwrap the
//!   nested Call, lower the `<path>` arg, dispatch to
//!   `__torajs_fs_size_sync`. Returns `i64` (-1 on missing /
//!   non-regular). The `Bun.file(path)` lowering ordinarily
//!   passthroughs the path Str unchanged, so we re-extract it from
//!   the AST rather than lowering the entire receiver Call (avoids
//!   an extra str dup + drop).
//! - The attributes of the native `Response` cell a `fetch(url)` the
//!   injection left free answers. The receiver is whatever the program
//!   bound the awaited fetch to, told by the checker's type
//!   `Type::Object("Response")`; each attribute is a load off the cell
//!   (`torajs_abi::response`). The status is an i64, so the load lines
//!   up with the Number ABI directly. A receiver that is an owned temp
//!   (`(await fetch(u)).status`) is released after the load, a string
//!   read off it detached first, as `ssa_lower_member::lower` does.
//!
//! Returns `Some(op)` on hit; `None` on miss (another member name, or
//! a receiver shape that does not match).

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj: ExprId,
    name: &str,
) -> Option<Operand> {
    match name {
        "size" => try_bun_file_size(ctx, obj),
        _ => try_response_attr(ctx, eid, obj, name),
    }
}

fn try_bun_file_size(ctx: &mut LowerCtx<'_>, obj: ExprId) -> Option<Operand> {
    let Expr::Call {
        callee: bf_callee, ..
    } = ctx.ast.get_expr(obj)
    else {
        return None;
    };
    let bf_callee = *bf_callee;
    let Expr::Member {
        obj: ns_id,
        name: m,
    } = ctx.ast.get_expr(bf_callee)
    else {
        return None;
    };
    if m != "file" {
        return None;
    }
    let ns_id = *ns_id;
    let Expr::Ident(ns) = ctx.ast.get_expr(ns_id) else {
        return None;
    };
    if ns != "Bun" {
        return None;
    }
    let path_eid = if let Expr::Call { args, .. } = ctx.ast.get_expr(obj).clone() {
        args[0]
    } else {
        unreachable!()
    };
    let path_op = ctx.lower_expr(path_eid);
    let cur_block = ctx.cur_block;
    let v = ctx.f.append_inst(
        cur_block,
        InstKind::Call(ctx.intrinsics.fs_size_sync, vec![path_op]),
        Type::I64,
        None,
    );
    Some(Operand::Value(v))
}

/// An attribute of the native Response cell (`torajs_abi::response`),
/// read off the cell: a Str borrowed from it as a struct field is.
fn try_response_attr(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj: ExprId,
    name: &str,
) -> Option<Operand> {
    use torajs_abi::response as r;
    let (ty, off) = match name {
        "status" => (Type::I64, r::STATUS_OFF),
        "ok" => (Type::Bool, r::OK_OFF),
        "redirected" => (Type::Bool, r::REDIRECTED_OFF),
        "bodyUsed" => (Type::Bool, r::USED_OFF),
        "statusText" => (Type::Str, r::STATUS_TEXT_OFF),
        "url" => (Type::Str, r::URL_OFF),
        "type" => (Type::Str, r::TYPE_OFF),
        _ => return None,
    };
    if !matches!(
        ctx.expr_types.get(&obj),
        Some(crate::check::Type::Object("Response"))
    ) {
        return None;
    }
    let resp_op = ctx.lower_expr(obj);
    if ctx.operand_ty(&resp_op) != Type::Response {
        return Some(read_by_name(ctx, (eid, obj), resp_op, name));
    }
    let cur_block = ctx.cur_block;
    let v = (ctx.f).append_inst(cur_block, InstKind::Load(ty, resp_op, off as u64), ty, None);
    // the cell's last reference may go with the receiver temp: a string
    // read off it takes its own first, which the consumer then owns
    let owned = owned_receiver(ctx, obj, &resp_op);
    if owned && !ty.is_copy() {
        ctx.emit_owned_result_inc(Operand::Value(v), ty);
        ctx.owned_member_reads.insert(eid);
    }
    if owned {
        ctx.emit_drop_value(resp_op, Type::Response);
    }
    Some(Operand::Value(v))
}

/// A receiver the checker types `Response` that is not lowered as the
/// native cell: a value cast to it (`x as Response`) or read out of an
/// `any` slot, which may hold anything. It has no cell layout to load
/// from, so the attribute is read by name through the any lane, as an
/// ordinary [[Get]] (`undefined` off a number, a TypeError off `null`).
/// The answer stays `any`: a `boolean` attribute read off a non-cell is
/// `undefined`, which no typed boolean holds, and each consumer crosses
/// an `any` by its own rule. `op` is `obj` lowered once.
fn read_by_name(
    ctx: &mut LowerCtx<'_>,
    (eid, obj): (ExprId, ExprId),
    op: Operand,
    name: &str,
) -> Operand {
    let ty = ctx.operand_ty(&op);
    let boxed = match ty {
        Type::Any => op,
        _ => ctx.box_to_any(op),
    };
    let owned = owned_receiver(ctx, obj, &op);
    let v = crate::ssa_lower_any_member::lower_any_member_read(ctx, eid, boxed, name);
    if owned {
        ctx.emit_drop_value(op, ty);
    }
    v
}

/// The Response receiver `obj` lowered to `op` is a temp its reader
/// releases: an owned shape, or an `await` of the fetch promise, whose
/// read of the settled value takes a reference of its own
/// (`ssa_lower_member_promise_value::cast_promise_value`).
pub(crate) fn owned_receiver(ctx: &LowerCtx<'_>, obj: ExprId, op: &Operand) -> bool {
    ctx.owned_temp_ty(obj, op).is_some() || ctx.ast.await_value_reads.contains(&obj)
}
