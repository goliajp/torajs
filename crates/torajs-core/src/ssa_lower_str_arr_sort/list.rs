//! The sort list of an in-place `sort` that runs user code —
//! §23.1.3.30 SortIndexedProperties reads the present elements into a
//! list, sorts the list and only then sets the values back. A
//! comparator (or an element's `toString`) that pops, pushes or
//! re-sorts the receiver changes the receiver, never the slots the
//! kernels are moving.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// Whether `xs.sort(cmp?)` can run user code while it sorts, so it
/// sorts a list instead of the receiver. A sort runs none when:
/// - the comparator is `(a, b) => a - b` (or `b - a`) over numbers,
///   which the runtime answers without calling it;
/// - there is no comparator and the elements are primitives, whose
///   ToString looks up no method;
/// - the elements are split views: an `Arr<Substr>` reaching a sort
///   with a comparator is a temporary no code can name (a binding the
///   comparator could reach is owned strings from its declaration).
pub(super) fn sort_runs_user_code(
    ctx: &LowerCtx<'_>,
    args: &[ExprId],
    cmp_ty: &Option<Type>,
    elem_ty: Type,
) -> bool {
    if elem_ty == Type::Substr {
        return false;
    }
    match cmp_ty {
        None => !matches!(
            elem_ty,
            Type::I64 | Type::I32 | Type::F64 | Type::Bool | Type::Str
        ),
        Some(t) => !super::helper::cmp_answered_natively(ctx, *t, args.first().copied(), elem_ty),
    }
}

/// The list: the receiver's element kind marked (the list shares its
/// references by it), the present elements copied with one reference
/// each. A list that leaves through a comparator's throw is released
/// as a throw temp. Answers the list and its throw-temp token.
pub(super) fn emit_stage(ctx: &mut LowerCtx<'_>, arr_ptr: ValueId) -> (ValueId, Option<usize>) {
    let ty = ctx.f.value_type(arr_ptr);
    if matches!(ty, Type::Arr(id) if ctx.arr_layouts[id.0 as usize] != Type::Any) {
        ctx.emit_arr_mark_kind(&Operand::Value(arr_ptr));
    }
    let list = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(ctx.intrinsics.arr_sort_stage, vec![Operand::Value(arr_ptr)]),
        ty,
        None,
    );
    ctx.emit_throw_check(None);
    let tok = Some(ctx.push_throw_temp(Operand::Value(list), ty));
    (list, tok)
}

/// Set the sorted list back into the receiver; the runtime takes the
/// list over on every path, a failing `Set` included.
pub(super) fn emit_write_back(
    ctx: &mut LowerCtx<'_>,
    arr_ptr: ValueId,
    (list, tok): (ValueId, Option<usize>),
    entry_len: ValueId,
) {
    ctx.unpark_owned_temp(tok);
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.arr_sort_write_back,
            vec![
                Operand::Value(arr_ptr),
                Operand::Value(list),
                Operand::Value(entry_len),
            ],
        ),
    );
    ctx.emit_throw_check(None);
}
