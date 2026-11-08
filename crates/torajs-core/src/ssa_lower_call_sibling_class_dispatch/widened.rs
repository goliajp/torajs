//! The any-widen clone a by-name method call was retargeted to.

use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Operand};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_vtable_dispatch::widened::{Rows, Wide};

/// The clone of `fn_name` taking some parameters as `any` that the
/// checker retargeted call `eid` to
/// (`check_type_of_call::any_widen::member`), if any.
fn clone_of(ctx: &LowerCtx<'_>, eid: ExprId, fn_name: &str) -> Option<FuncId> {
    let mono = ctx.call_retargets.get(&eid)?;
    mono.strip_prefix(fn_name)?.strip_prefix("$$anyw")?;
    ctx.fn_table.get(mono).copied()
}

/// The rows a call whose receiver may run several bodies splits to, and
/// the clone it was retargeted to: the plan's, or, when the receiver
/// runs `fn_name` alone (`one`), the clone of it the checker named.
pub(super) fn faces(
    ctx: &LowerCtx<'_>,
    eid: ExprId,
    wide: Option<Wide>,
    (fn_name, one): (&str, bool),
) -> (Option<Rows>, Option<FuncId>) {
    match wide.and_then(Wide::into_rows) {
        Some(r) => {
            let head = r.head;
            (Some(r), Some(head))
        }
        None => (None, one.then(|| clone_of(ctx, eid, fn_name)).flatten()),
    }
}

/// The call of the one clone `c` with `argv`: split on the widened
/// scalar arguments, or straight to the clone when a widened parameter
/// is heap-typed (no inline test tells its kind).
pub(super) fn call_clone(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    c: FuncId,
    argv: Vec<Operand>,
) -> Operand {
    let v = match crate::ssa_lower_call_terminal::any_split::emit(ctx, eid, c, &argv) {
        Some(v) => v,
        None => {
            let ret_ty = ctx.f_ret_type_hint(c);
            let call = InstKind::Call(c, argv);
            if ret_ty == crate::ssa::Type::Void {
                ctx.f.append_void(ctx.cur_block, call);
                Operand::ConstPtrNull
            } else {
                Operand::Value(ctx.f.append_inst(ctx.cur_block, call, ret_ty, None))
            }
        }
    };
    ctx.emit_throw_check(Some(c));
    v
}

/// The call of `w`, whose receiver may run several bodies, `typed`
/// emitting the lane's own typed call.
pub(super) fn slot_call(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    w: &Rows,
    argv: Vec<Operand>,
    typed: impl FnOnce(&mut LowerCtx<'_>, Vec<Operand>) -> Operand,
) -> Operand {
    let v = crate::ssa_lower_call_vtable_dispatch::widened::emit(ctx, eid, w, argv, typed);
    if w.throws {
        ctx.emit_throw_check(None);
    }
    v
}
