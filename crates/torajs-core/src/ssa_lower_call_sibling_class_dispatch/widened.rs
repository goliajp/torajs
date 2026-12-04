//! The any-widen clone a by-name method call was retargeted to.

use super::crossing::Own;
use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Operand, Type};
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
    let clone = crate::ssa::CallTarget::transitional(c);
    // the throw check reads the face that may throw, as the direct
    // call's split does
    let (v, thrower) =
        match crate::ssa_lower_call_terminal::any_split::emit(ctx, eid, clone.clone(), &argv) {
            Some(split) => split,
            None => {
                let ret_ty = ctx.f_ret_type_hint(c);
                let call = InstKind::Call(clone, argv);
                let v = if ret_ty == crate::ssa::Type::Void {
                    ctx.f.append_void(ctx.cur_block, call);
                    Operand::ConstPtrNull
                } else {
                    Operand::Value(ctx.f.append_inst(ctx.cur_block, call, ret_ty, None))
                };
                (v, c)
            }
        };
    ctx.emit_throw_check(Some(thrower));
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

/// The parameter types of `fid`'s signature.
pub(super) fn typed_sig(ctx: &LowerCtx<'_>, fid: FuncId) -> Vec<Type> {
    (ctx.fn_sig_ids.get(&fid)).map_or_else(Vec::new, |s| ctx.fn_sigs[s.0 as usize].0.clone())
}

/// A call the clones serve hands `undefined` at each position it leaves
/// to its bodies' own defaults where the clone takes the parameter as
/// `any`: the guard of the clone the instance runs binds that body's
/// own default. The typed face fills each row's own literal at the
/// typed signature `typed_tys`.
pub(super) fn clone_own<'a>(
    ctx: &mut LowerCtx<'_>,
    own: Option<Own<'a>>,
    typed_tys: &'a [Type],
    argv: &mut [Operand],
) -> Option<Own<'a>> {
    let (o, (at, tys)) = own?;
    for i in o.positions().filter(|&i| tys.get(i) == Some(&Type::Any)) {
        let mut v = Vec::with_capacity(1);
        crate::ssa_lower_call_terminal::pad_undef_tail(ctx, &[Type::Any], 1, &mut v);
        argv[at + i] = v[0];
    }
    Some((o, (at, typed_tys.get(at..).unwrap_or(&[]))))
}
