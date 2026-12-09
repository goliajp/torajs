//! interim-shape-check: an `any` value written into a single-family
//! heap slot (a `Map`, a `Date`, ...) is checked for the slot's cell tag
//! before [`super::any_into_pointer_slot`] takes its bits as a cell; a
//! value of another kind is a TypeError where it is stored, not a
//! foreign cell read as the slot's own. Delete this file, the kernel
//! declaration and every call (`git grep interim-shape-check`) once no
//! slot of a heap type is handed an `any` value any more.

use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_checked_cast::{CastSlot, site_line};

/// interim-shape-check: emit the check of `v` (an `any` operand) about to
/// enter a slot of type `slot_ty`, and answer whether it did; the caller
/// then emits the throw check. A function slot is not checked here, nor
/// a `Promise` slot unless `promise` says this boundary checks one, nor a
/// slot whose cells wear no single tag. The check is emitted only where
/// the callers of the current function check after the call
/// ([`interim_gate`]) and the program declared the kernel.
#[track_caller]
pub(crate) fn interim_shape_check(
    ctx: &mut LowerCtx<'_>,
    slot_ty: Type,
    v: Operand,
    slot: CastSlot,
    promise: bool,
) -> bool {
    use torajs_abi::Tag;
    let Some(tag) = crate::ssa_lower_checked_cast::plan::cell_tag(slot_ty) else {
        return false;
    };
    let word = match tag {
        Tag::Map => "Map",
        Tag::Set => "Set",
        Tag::Date => "Date",
        Tag::RegExp => "RegExp",
        Tag::Promise if promise => "Promise",
        Tag::Symbol => "symbol",
        Tag::BigInt => "bigint",
        Tag::WeakRef => "WeakRef",
        Tag::WeakMap => "WeakMap",
        Tag::WeakSet => "WeakSet",
        _ => return false,
    };
    let kernel = (ctx.fn_table).kernel(crate::ssa_lower_intrinsics_any_cast::INTERIM_CHECK_CELL);
    let gate = match kernel {
        Some(_) => interim_gate(ctx),
        None => "undeclared",
    };
    crate::boundary_census::note("TT", ctx.f.name.as_str(), None, gate);
    let Some(k) = kernel.filter(|_| gate.starts_with("checked")) else {
        return false;
    };
    let site = site_line(slot, word);
    let site = Operand::Value(ctx.intern_string_literal(site.as_str()));
    let argv = vec![v, Operand::ConstI64(tag as i64), site];
    ctx.f.append_void(ctx.cur_block, InstKind::call(k, argv));
    true
}

/// [`interim_shape_check`] followed by its throw check, at a slot that
/// stores the value (a field, an object literal member): a `Promise`
/// slot is tested there.
#[track_caller]
pub(crate) fn interim_check_store(ctx: &mut LowerCtx<'_>, slot_ty: Type, v: Operand) {
    interim_check(ctx, (slot_ty, v), CastSlot::Store, true);
}

/// [`interim_check_store`] at a binding or global that is assigned.
#[track_caller]
pub(crate) fn interim_check_assign(ctx: &mut LowerCtx<'_>, slot_ty: Type, v: Operand) {
    interim_check(ctx, (slot_ty, v), CastSlot::Assign, false);
}

/// [`interim_check_store`] at a parameter.
#[track_caller]
pub(crate) fn interim_check_pass(ctx: &mut LowerCtx<'_>, slot_ty: Type, v: Operand) {
    interim_check(ctx, (slot_ty, v), CastSlot::Pass, false);
}

/// [`interim_check_store`] at a global's `as`.
#[track_caller]
pub(crate) fn interim_check_cast(ctx: &mut LowerCtx<'_>, slot_ty: Type, v: Operand) {
    interim_check(ctx, (slot_ty, v), CastSlot::Cast, false);
}

#[track_caller]
fn interim_check(
    ctx: &mut LowerCtx<'_>,
    (slot_ty, v): (Type, Operand),
    slot: CastSlot,
    promise: bool,
) {
    if interim_shape_check(ctx, slot_ty, v, slot, promise) {
        ctx.check_kernel();
    }
}

/// interim-shape-check: how a test in the current function stands with
/// its callers' throw checks (`Predicted::interim_gate`); a test is
/// emitted only where the answer starts with `checked`.
pub(crate) fn interim_gate(ctx: &LowerCtx<'_>) -> &'static str {
    (ctx.may_throw_fns).interim_gate(ctx.f.name.as_str(), ctx.is_main_fn)
}

/// interim-shape-check: the element positions of the callback of the
/// builtin array higher-order call `callee`, and the cell type its
/// receiver's elements already have: the receiver's static type is an
/// array whose element type is one single-family heap type, `null` /
/// `undefined` admitted. An element held boxed reaches the callback as
/// an `any` value, yet its kind is already the slot's.
pub(crate) fn interim_hof_elem(
    ctx: &LowerCtx<'_>,
    callee: crate::ast::ExprId,
) -> Option<(&'static [usize], Type)> {
    let crate::ast::Expr::Member { obj, name } = ctx.ast.get_expr(callee) else {
        return None;
    };
    let positions = crate::ast_closure_param_tag_hof::hof_elem_positions(name)?;
    let Some(crate::check::Type::Array(elem)) = ctx.expr_types.get(obj) else {
        return None;
    };
    Some((positions, cell_family(elem)?))
}

fn cell_family(t: &crate::check::Type) -> Option<Type> {
    use crate::check::Type as C;
    Some(match t {
        C::Nullable(t, _) => return cell_family(t),
        C::Map(..) => Type::Map,
        C::Set => Type::Set,
        C::Date => Type::Date,
        C::RegExp => Type::RegExp,
        C::WeakRef => Type::WeakRef,
        C::WeakMap => Type::WeakMap,
        C::WeakSet => Type::WeakSet,
        C::Symbol => Type::Symbol,
        C::BigInt => Type::BigInt,
        _ => return None,
    })
}

/// interim-shape-check: whether the argument at callback parameter
/// `param` of a call that [`interim_hof_elem`] holds for is an element
/// whose static type already fits the slot `slot_ty`, so it is no test
/// site.
pub(crate) fn interim_elem_fits(ctx: &LowerCtx<'_>, param: Option<usize>, slot_ty: Type) -> bool {
    matches!(ctx.interim_hof_elem, Some((ps, t))
        if t == slot_ty && param.is_some_and(|p| ps.contains(&p)))
}
