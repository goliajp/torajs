//! Type-boundary conversions for `let` init values, extracted from
//! [`crate::ssa_lower_stmt_let_decl`] to keep that file under 500
//! lines. Two crossings and their kind table:
//!
//! - `maybe_any_to_typed_scalar` — an `any` init under a `number` /
//!   `string` / `boolean` annotation decodes at the binding boundary.
//! - `maybe_arr_any_to_typed` — an `Array<Any>` init under a typed
//!   `Array<T>` annotation decode-copies into a fresh typed block.
//!   Also serves the return-boundary caller in
//!   `ssa_lower_stmt_return` and the global lane.

use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// An `any` init bound to a `number` / `string` / `boolean`
/// annotation: §7.1.4 ToNumber via `any_to_number` / §7.1.17 ToString
/// via `coerce_to_str` / §7.1.2 ToBoolean via `coerce_to_bool`, so
/// the slot holds what the box carried rather than the box's bits.
/// Answers `(value, converted)`; a `true` flag means what it means for
/// [`maybe_arr_any_to_typed`]: the binding owns its result outright and
/// neither aliases nor shares the source.
///
/// Only an ANNOTATED binding crosses: without an annotation the slot
/// type follows the init (`finalize_and_bind` re-reads `operand_ty`),
/// so `any` stays `any` and there is nothing to decode.
///
/// Ownership differs by row, and both ends are settled here:
/// `any_to_number` only READS its argument (chunk 566) and leaves a
/// Copy slot behind, while `coerce_to_str` mints a fresh-owned Str the
/// binding then drops at scope close. Either way an owned Any temp (a
/// call result, a fresh box) still carries a stake the new slot won't
/// answer for — `release_owned_temp` settles it, and leaves borrow
/// shapes (Ident / Member / Index) untouched since their source keeps
/// its own.
///
/// A read of an `any` value, an `as any` cast, an operator typed `any`
/// or a call answering `any` never gets here: the binding holds the box
/// itself (`check_stmt_let_decl::any_scalar_slot`). What still crosses
/// is a `JSON.parse` / `Object.fromEntries` call, whose typed lanes
/// decode into the declared type.
pub(crate) fn maybe_any_to_typed_scalar(
    ctx: &mut LowerCtx,
    type_ann: Option<&String>,
    ty: Type,
    init: ExprId,
    init_val: Operand,
) -> (Operand, bool) {
    if type_ann.is_none() {
        return (init_val, false);
    }
    // A heap value reaching a scalar slot: it gets here through `as
    // any`, which lowers to the value's OWN representation while the
    // checker admits Any into the slot — so the operand's static type
    // is the heap one and none of the Any arms below ever see it. The
    // slot then read the POINTER as its scalar: `let s: string = ([4]
    // as any)` answered "\u0001". Boxing is an rc-neutral encode of
    // the init's own reference (the same step the argument position
    // has always taken), so `release_owned_temp` below still settles
    // the original.
    let source = init_val;
    let init_val =
        if crate::ssa_lower_call_arg_conv::heap_into_primitive(ty, ctx.operand_ty(&init_val)) {
            ctx.box_to_any(init_val)
        } else {
            init_val
        };
    if ctx.operand_ty(&init_val) != Type::Any {
        return (init_val, false);
    }
    use crate::ssa_lower_checked_cast::{Admits, CastScope, CastSlot};
    // `string | undefined` is storage-identical to `string` by the time
    // `ty` exists, so the annotation text is the only place left that
    // knows the union admits undefined. Without this the cast rejects
    // the union's own member and a legal program becomes a TypeError.
    let admits = match type_ann {
        Some(t) if crate::check_type_ann::is_nullish_marker(t) => Admits::OrUndefined,
        _ => Admits::Exact,
    };
    let cast = ctx.checked_cast(init_val, ty, CastSlot::Assign, CastScope::Annotated, admits);
    let decoded = match ty {
        _ if cast.is_some() => cast.expect("guard just tested it"),
        Type::I64 | Type::F64 => ctx.coerce_any_to_number(init_val, ty),
        // A declared `string` slot, not a ToString site: `undefined`
        // keeps the Str undefined sentinel. Running the real §7.1.17
        // here spelled it as the six-letter TEXT "undefined" (and
        // `null` as "null"), so `let s: string | undefined = (undefined
        // as any)` answered a 9-character string — `s === undefined`
        // false, `typeof s` "string", where bun says undefined. The
        // sentinel is what every other boundary into a Str slot
        // already uses: the boxed param adapter
        // (`__torajs_anyv_to_str_param`, the same kernel), a missing
        // argument, and `str_undef_sentinel_for`'s literal path.
        Type::Str => {
            let v = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::Call(ctx.intrinsics.any_to_str_slot, vec![init_val]),
                Type::Str,
                None,
            );
            Operand::Value(v)
        }
        // §7.1.2 ToBoolean via coerce_to_bool's Any arm; without this
        // row a `boolean` binding took the box's raw bits (a `false`
        // box is a non-zero pattern, so every any-held value read as
        // true)
        Type::Bool => ctx.coerce_to_bool(init_val),
        // An object layout the annotation names takes the value only as
        // the cell it is (`ssa_lower_checked_cast::obj`).
        Type::Obj(sid) => {
            let ann = type_ann.expect("an unannotated binding returned above");
            match ctx.checked_cast_obj(init_val, sid, ann, CastSlot::Assign) {
                Some(v) => v,
                None => return (init_val, false),
            }
        }
        // an array of object layouts takes each element as the element
        // slot would
        Type::Arr(_) => {
            let ann = type_ann.expect("an unannotated binding returned above");
            match ctx.checked_cast_obj_arr(init_val, ty, ann, CastSlot::Assign) {
                Some(v) => v,
                None => return (init_val, false),
            }
        }
        // a function's box is its cell; the binding owns it as it
        // would the box
        Type::Closure(_) if admits == Admits::OrUndefined => {
            let v = crate::ssa_lower_assign_slot_fit::any_into_pointer_slot(ctx, ty, init_val);
            return (v, false);
        }
        // so is any other single-family heap value's (a `Map`, a
        // `Date`, ...): `undefined` and `null` take the slot's own
        // spelling rather than their box's bits (`m || undefined`)
        t if crate::ssa_lower_assign_slot_fit::any_into_heap_slot(t, Type::Any) => {
            let v = crate::ssa_lower_assign_slot_fit::any_into_pointer_slot(ctx, ty, init_val);
            return (v, false);
        }
        _ => return (init_val, false),
    };
    // The original reference, not the box: boxing above re-encoded it
    // rather than taking a stake of its own.
    ctx.release_owned_temp(init, &source);
    (decoded, true)
}

/// `Array<Any>` init bound to a typed `Array<T>` annotation:
/// decode-copy into a fresh typed block via
/// `__torajs_arr_any_to_typed` (mismatch = catchable TypeError).
/// Answers `(value, converted)`; on a `false` flag the init value is
/// bound as it is, and the caller shares or takes it as for any other
/// init. Gated on the init's Any elem + a mappable
/// target kind so typed→typed decls pay no call.
pub(crate) fn maybe_arr_any_to_typed(
    ctx: &mut LowerCtx,
    ty: Type,
    init: ExprId,
    init_val: Operand,
) -> (Operand, bool) {
    let init_ty = ctx.operand_ty(&init_val);
    // An `any` value's block holds NaN-boxed slots, which a typed
    // binding cannot share: whatever answered it (`anyArr()`,
    // `src.map(f)` off an `any` receiver) is decoded, as before.
    if init_ty == Type::Any {
        if !ctx.expr_owned_shape(init) {
            return (init_val, false);
        }
        return any_box_to_typed_arr(ctx, ty, init, init_val);
    }
    // a typed `Array<Any>` is copied only when fresh: nothing else holds
    // it, so the decode-copy is unobservable; any other init (`const t:
    // number[] = src`, or a call answering an array something else
    // holds) is a JS reference alias, and a copy would detach `t` from
    // the other holder's later mutations, so those bind the `Array<Any>`
    // block as it is, under the typed annotation
    if !fresh_array(ctx.ast, ctx.expr_types, init, FreshVia::ArrayCtor) {
        return (init_val, false);
    }
    let (Type::Arr(ann_id), Type::Arr(init_id)) = (&ty, &init_ty) else {
        return (init_val, false);
    };
    if ctx.arr_layouts[init_id.0 as usize] != Type::Any
        || ctx.arr_layouts[ann_id.0 as usize] == Type::Any
    {
        return (init_val, false);
    }
    let Some(kind) = arr_elem_kind_const(&ctx.arr_layouts[ann_id.0 as usize]) else {
        return (init_val, false);
    };
    let fid = *ctx
        .fn_table
        .get("__torajs_arr_any_to_typed")
        .expect("__torajs_arr_any_to_typed intrinsic missing");
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(fid, vec![init_val, Operand::ConstI64(kind)]),
        ty,
        None,
    );
    ctx.emit_throw_check(None);
    // A fresh owned init (Call / literal) hands its only ref off
    // here; a borrowed shape (Ident / Member) keeps the source
    // binding's stake untouched (the helper always copies).
    ctx.release_owned_temp(init, &init_val);
    (Operand::Value(v), true)
}

/// An owned `any` value (`xs.map(anyCb)`, whose kernel answers an
/// `Array<Any>` block behind an `any` type) under a typed `Array<T>`
/// annotation or return type: the same decode-copy through
/// `__torajs_arr_from_any_typed`. Taking the box's bits as the typed
/// block read every slot as a NaN-box (0.5 printed 1.4375).
fn any_box_to_typed_arr(
    ctx: &mut LowerCtx,
    ty: Type,
    init: ExprId,
    init_val: Operand,
) -> (Operand, bool) {
    let Some(kind) = crate::ssa_lower_assign_slot_fit::arr_slot_takes_any(ctx, ty, Type::Any)
    else {
        return (init_val, false);
    };
    let fid = *ctx
        .fn_table
        .get("__torajs_arr_from_any_typed")
        .expect("__torajs_arr_from_any_typed intrinsic missing");
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(fid, vec![init_val, Operand::ConstI64(kind)]),
        ty,
        None,
    );
    ctx.emit_throw_check(None);
    ctx.release_owned_temp(init, &init_val);
    (Operand::Value(v), true)
}

/// Target elem type → `ARR_KIND_*` constant for the assign-boundary
/// conversion (mirror of `arr_kind_chain`'s low bits). `None` = no
/// runtime kind can express the elem, and the decl converts nothing.
pub(crate) fn arr_elem_kind_const(elem: &Type) -> Option<i64> {
    Some(match elem {
        Type::I64 | Type::I32 => 1,
        Type::F64 => 2,
        Type::Bool => 3,
        t if t.is_refcounted() => 4,
        _ => return None,
    })
}

/// Array methods that answer an array no other name holds yet.
const FRESH_ARRAY_METHODS: [&str; 10] = [
    "map",
    "filter",
    "slice",
    "concat",
    "flat",
    "flatMap",
    "toSorted",
    "toReversed",
    "toSpliced",
    "with",
];

/// The built-in calls besides a [`FRESH_ARRAY_METHODS`] call on an
/// array that [`fresh_array`] counts.
#[derive(Clone, Copy)]
pub(crate) enum FreshVia {
    /// `s.split(sep)` on a string.
    Split,
    /// `Array.from` / `Array.of` on the global `Array`.
    ArrayCtor,
}

/// Does `e` answer an array nothing else holds: an array literal, or
/// what a built-in that allocates its result returns (a
/// [`FRESH_ARRAY_METHODS`] call on an array, or the calls `via` names)?
/// A call to anything else may hand out an array it keeps.
pub(crate) fn fresh_array(
    ast: &Ast,
    types: &HashMap<ExprId, crate::check::Type>,
    e: ExprId,
    via: FreshVia,
) -> bool {
    use crate::check::Type as T;
    match ast.get_expr(e) {
        Expr::Array(_) => true,
        Expr::Call { callee, .. } => match ast.get_expr(*callee) {
            Expr::Member { obj, name } => match (types.get(obj), via) {
                (Some(T::Array(_)), _) => FRESH_ARRAY_METHODS.contains(&name.as_str()),
                (Some(T::String), FreshVia::Split) => name == "split",
                // the checker types `Array` so only while it names the
                // global constructor, not a binding shadowing it
                (Some(T::Object("Array")), FreshVia::ArrayCtor) => {
                    matches!(name.as_str(), "from" | "of")
                }
                _ => false,
            },
            _ => false,
        },
        Expr::As { expr, .. } | Expr::Sequence { right: expr, .. } => {
            fresh_array(ast, types, *expr, via)
        }
        _ => false,
    }
}
