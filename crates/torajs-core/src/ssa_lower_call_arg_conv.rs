//! The one contract for what has to happen to an argument on its way
//! into a parameter slot.
//!
//! Every call lane has to answer the same question — the argument's
//! bits are shaped like `actual`, the callee will read them as
//! `expected`, so what converts? Each lane used to answer it with its
//! own hand-written `match`, and **the eight copies each knew a
//! different subset**: the direct-call helper and the local-closure
//! lane carried both number lanes but not BigInt; the three
//! fn-indirect copies carried the Any directions but not the number
//! ones (two of them carried nothing but boxing); the fn-value lane
//! carried Any and Substr but not the number ones; and three
//! higher-order call stations each patched a single direction back in
//! on their own side.
//!
//! Nothing announced a gap. A missing direction hands the callee bits
//! shaped for the other lane and it reads them raw — an integer
//! arriving at an f64 parameter is a silent wrong number, not a
//! crash. Worse, **widening a parameter is what makes two call sites
//! disagree, so the call that breaks is never the one that caused
//! it**.
//!
//! So the decision lives here, once, and the lanes keep only their own
//! bookkeeping (which genuinely differs — who owns a freshly minted
//! temp, and when it is released, is a per-lane fact).

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// What an argument of type `actual` needs to reach an `expected`
/// parameter. [`arg_conv`] is the only thing that produces one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArgConv {
    /// The bits already fit the parameter's lane.
    None,
    /// Between the two number lanes. A JS `number` is one f64; I64 is
    /// the narrower shape of the same value, so crossing is a real
    /// conversion rather than a reinterpretation.
    ToF64,
    ToI64,
    /// Into the Any lane — a pure bit-encode.
    BoxAny,
    /// Out of the Any lane into a number lane (the payload says which).
    AnyToNumber(Type),
    AnyToBool,
    /// Out of the Any lane into `Str` / `BigInt`. Both mint a fresh
    /// owned value that the calling lane releases after the call — the
    /// callee's parameter is a `+0` borrow per the SHARE convention.
    AnyToStr,
    AnyToBigInt,
    /// A borrowed `Substr` view materialized into an owned `Str`, also
    /// released by the calling lane after the call.
    SubstrToStr,
    /// A bare function pointer into a closure parameter: the function's
    /// value is its canonical cell, built from its forwarder shell.
    FnSigToClosure,
    /// Out of the Any lane into a pointer slot that spells `undefined`
    /// with a cell: a cell's box is its pointer, the `null` box the
    /// null pointer and the `undefined` box the slot's undefined cell.
    AnyToPtr,
}

/// The contract. `expected` is the parameter's type, `actual` the
/// argument's.
///
/// Order matters only where two arms could both match: `Substr` is
/// checked before the Any arms because a `Substr` is not an `Any`, and
/// the Any-out arms are listed before the number-lane arms because an
/// `Any` argument is never also an `I64`.
pub(crate) fn arg_conv(expected: Type, actual: Type) -> ArgConv {
    match (expected, actual) {
        // A view borrows its bytes from another string; a `Str`
        // parameter outlives the view's guarantees.
        (Type::Str, Type::Substr) => ArgConv::SubstrToStr,
        (Type::Any, Type::Any) => ArgConv::None,
        (Type::Any, _) => ArgConv::BoxAny,
        (Type::F64 | Type::I64, Type::Any) => ArgConv::AnyToNumber(expected),
        (Type::Bool, Type::Any) => ArgConv::AnyToBool,
        (Type::Str, Type::Any) => ArgConv::AnyToStr,
        (Type::BigInt, Type::Any) => ArgConv::AnyToBigInt,
        (e, Type::Any)
            if e != Type::Substr
                && crate::ssa_lower_binop_null_undef::undef_cell_sym(e).is_some() =>
        {
            ArgConv::AnyToPtr
        }
        (Type::F64, Type::I64 | Type::Bool) => ArgConv::ToF64,
        (Type::I64, Type::F64 | Type::Bool) => ArgConv::ToI64,
        (Type::Closure(_), Type::FnSig(_)) => ArgConv::FnSigToClosure,
        _ => ArgConv::None,
    }
}

/// A heap value meeting a primitive slot (`string` / `number` /
/// `boolean`) of another type. It gets there only through `x as any`,
/// which lowers to x's own representation while the checker admits
/// Any into the slot — so the value has to be boxed and take the Any
/// conversion, or its pointer is read as the slot's type.
pub(crate) fn heap_into_primitive(expected: Type, actual: Type) -> bool {
    matches!(expected, Type::Str | Type::I64 | Type::F64 | Type::Bool)
        && actual.is_refcounted()
        && actual != Type::Any
        && actual != expected
        && !(expected == Type::Str && actual == Type::Substr)
}

/// Emit whatever the contract says this argument needs, and answer the
/// operand that belongs in `argv`.
///
/// A conversion that mints a fresh owned value is pushed onto `owned`
/// with its type; the calling lane releases those once the call
/// returns, because the callee's parameter is a `+0` borrow per the
/// SHARE convention.
///
/// `arg` is the argument's expression — boxing reads its static type so
/// an `undefined` / `null` literal keeps its own tag instead of being
/// encoded as whatever its lowered operand happens to look like. Lanes
/// holding only operands (the fn-value lane) match on [`arg_conv`]
/// directly instead; their boxing also has to settle refcounts, which
/// is a fact about that lane rather than about the conversion.
#[track_caller]
pub(crate) fn emit_arg_conv(
    ctx: &mut LowerCtx<'_>,
    expected: Type,
    arg: ExprId,
    op: Operand,
    owned: &mut Vec<(Operand, Type)>,
) -> Operand {
    // RFC 20260710 C1, at the ARGUMENT position — an `undefined`
    // actual for a sentinel-capable formal must arrive as that width's
    // undefined cell, not as the NULL its literal lowers to. The field
    // position has always done this; a call had no such step, so
    // `f(undefined)` on `f(x: string | undefined)` bound null and every
    // `x === undefined` test inside answered false. `str_undef_sentinel_for`
    // answers None for Any (which boxes to ANY_UNDEF on its own) and
    // for the scalar widths, so those lanes are untouched.
    if let Some(sentinel) = ctx.undef_value_cell(arg, expected) {
        return sentinel;
    }
    let actual = ctx.operand_ty(&op);
    crate::ast_closure_param_tag::fn_repr::today::bad_edge(ctx, "arg", Some(arg), expected, actual);
    // A split product meeting an owned-string parameter (rotation 469,
    // plan-state 469-01): the callee decodes owned cells, so a fresh
    // product is materialized in place and a borrowed one is copied
    // out, the copy released by the calling lane after the call.
    if crate::ssa_lower_assign_slot_fit::arr_views_into_owned_slot(ctx, expected, actual) {
        if ctx.expr_transfers_ownership(arg) {
            return crate::ssa_lower_assign_slot_fit::materialize_fresh_views(ctx, expected, op);
        }
        let copy = crate::ssa_lower_assign_slot_fit::copy_views_out(ctx, expected, op);
        owned.push((copy, expected));
        return copy;
    }
    if heap_into_primitive(expected, actual) {
        // The box is an rc-neutral encode of the argument's own
        // reference; the lane still releases the argument as itself.
        let boxed = ctx.box_to_any(op);
        return emit_arg_conv(ctx, expected, arg, boxed, owned);
    }
    use crate::ssa_lower_checked_cast::{Admits, CastScope, CastSlot};
    // RFC 20260922 C1 — the cast decision is about a boundary the
    // PROGRAM wrote. Two edges reaching here are compiler-authored
    // and are not that:
    //
    // - the spread lane's declared-parameter unpack hands this
    //   function the Spread node in place of a per-argument
    //   expression, because there is none: the value came off argv,
    //   and past the end of a short spread §10.2.11 says the
    //   parameter simply IS undefined.
    // - `apply_spread_args` expands a trailing spread against a
    //   fixed-arity callee into one `src[j]` read per parameter, and
    //   a source too short to cover them reads past its end.
    //
    // Casting either turns a legal program into a TypeError — the
    // `super-spread-into-declared-ctor` / `check-fn-spread-short-source`
    // shapes, one per edge.
    let synthetic_edge = matches!(ctx.ast.get_expr(arg), Expr::Spread { .. })
        || ctx.ast.spread_filled_args.contains(&arg);
    // an argument the checker passed as maybe `undefined` (an element of
    // `(F | undefined)[]`), or one off a synthetic edge, passes as it is
    if matches!(expected, Type::Closure(_))
        && actual == Type::Any
        && (synthetic_edge || crate::ssa_lower_assign_slot_fit::nullish_admitted(ctx, arg))
    {
        return crate::ssa_lower_assign_slot_fit::any_into_pointer_slot(ctx, expected, op);
    }
    if !synthetic_edge
        && let Some(v) = ctx.checked_cast(
            op,
            expected,
            CastSlot::Pass,
            CastScope::Annotated,
            Admits::Exact,
        )
    {
        if expected == Type::Str {
            owned.push((v, Type::Str));
        }
        return v;
    }
    let conv = arg_conv(expected, actual);
    note_any_conv(ctx, conv, Some(arg), expected);
    match conv {
        ArgConv::None => op,
        ArgConv::ToF64 => ctx.coerce_to_f64(op),
        ArgConv::ToI64 => ctx.coerce_to_i64(op),
        // the parameter borrows its argument, so a view's box is the
        // lane's to release
        ArgConv::BoxAny if actual == Type::Substr => {
            let boxed = ctx.box_with_stake(op);
            owned.push((boxed, Type::Any));
            boxed
        }
        ArgConv::BoxAny => ctx.box_to_any_from_expr(arg, op),
        ArgConv::AnyToNumber(t) => ctx.coerce_any_to_number(op, t),
        ArgConv::AnyToBool => ctx.coerce_to_bool(op),
        ArgConv::AnyToStr => {
            let s = ctx.coerce_to_str(op, Type::Any);
            owned.push((s, Type::Str));
            s
        }
        ArgConv::AnyToBigInt => {
            let b = ctx.coerce_any_to_bigint(op);
            owned.push((b, Type::BigInt));
            b
        }
        ArgConv::SubstrToStr => {
            let v = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::call(ctx.intrinsics.substr_to_owned, vec![op]),
                Type::Str,
                None,
            );
            owned.push((Operand::Value(v), Type::Str));
            Operand::Value(v)
        }
        ArgConv::FnSigToClosure => {
            let cell = crate::ssa_lower_call_fn_cell::fn_value_cell(ctx, expected, arg, op);
            owned.push((cell, ctx.operand_ty(&cell)));
            cell
        }
        ArgConv::AnyToPtr => {
            // interim-shape-check: drop once no parameter of a heap type is passed an `any` value
            crate::ssa_lower_assign_slot_fit::interim_check_pass(ctx, expected, op);
            crate::ssa_lower_assign_slot_fit::any_into_pointer_slot(ctx, expected, op)
        }
    }
}

/// Note an any-to-scalar conversion of an argument for the boundary
/// census: an inline construction's field values are element writes,
/// every other caller passes a parameter.
#[track_caller]
pub(crate) fn note_any_conv(ctx: &LowerCtx<'_>, conv: ArgConv, arg: Option<ExprId>, ty: Type) {
    use ArgConv::{AnyToBigInt, AnyToBool, AnyToNumber, AnyToStr};
    if crate::boundary_census::on()
        && matches!(conv, AnyToNumber(_) | AnyToBool | AnyToStr | AnyToBigInt)
    {
        let file = std::panic::Location::caller().file();
        let row = if file.ends_with("inline_push.rs") {
            "C7"
        } else {
            "C3"
        };
        crate::boundary_census::note_ty(row, ctx.f.name.as_str(), arg, ty);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_lanes_convert_nothing() {
        for t in [Type::I64, Type::F64, Type::Any, Type::Str, Type::Bool] {
            assert_eq!(arg_conv(t, t), ArgConv::None);
        }
    }

    #[test]
    fn both_number_lanes_cross() {
        assert_eq!(arg_conv(Type::F64, Type::I64), ArgConv::ToF64);
        assert_eq!(arg_conv(Type::I64, Type::F64), ArgConv::ToI64);
        assert_eq!(arg_conv(Type::F64, Type::Bool), ArgConv::ToF64);
        assert_eq!(arg_conv(Type::I64, Type::Bool), ArgConv::ToI64);
    }

    #[test]
    fn any_goes_both_ways() {
        assert_eq!(arg_conv(Type::Any, Type::I64), ArgConv::BoxAny);
        assert_eq!(arg_conv(Type::Any, Type::Str), ArgConv::BoxAny);
        assert_eq!(
            arg_conv(Type::F64, Type::Any),
            ArgConv::AnyToNumber(Type::F64)
        );
        assert_eq!(
            arg_conv(Type::I64, Type::Any),
            ArgConv::AnyToNumber(Type::I64)
        );
        assert_eq!(arg_conv(Type::Bool, Type::Any), ArgConv::AnyToBool);
        assert_eq!(arg_conv(Type::Str, Type::Any), ArgConv::AnyToStr);
        assert_eq!(arg_conv(Type::BigInt, Type::Any), ArgConv::AnyToBigInt);
    }

    #[test]
    fn an_any_value_meets_a_pointer_slot_through_its_own_spellings() {
        let sig = crate::ssa::SigId(0);
        for t in [Type::Map, Type::Date, Type::Closure(sig), Type::Ptr] {
            assert_eq!(arg_conv(t, Type::Any), ArgConv::AnyToPtr);
        }
        assert_eq!(arg_conv(Type::Substr, Type::Any), ArgConv::None);
        assert_eq!(arg_conv(Type::Map, Type::Map), ArgConv::None);
    }

    #[test]
    fn a_view_materializes_only_for_a_str_param() {
        assert_eq!(arg_conv(Type::Str, Type::Substr), ArgConv::SubstrToStr);
        assert_eq!(arg_conv(Type::Any, Type::Substr), ArgConv::BoxAny);
        assert_eq!(arg_conv(Type::Substr, Type::Substr), ArgConv::None);
    }

    #[test]
    fn a_fn_pointer_takes_a_cell_only_for_a_closure_param() {
        let sig = crate::ssa::SigId(0);
        assert_eq!(
            arg_conv(Type::Closure(sig), Type::FnSig(sig)),
            ArgConv::FnSigToClosure
        );
        assert_eq!(arg_conv(Type::FnSig(sig), Type::FnSig(sig)), ArgConv::None);
        assert_eq!(
            arg_conv(Type::FnSig(sig), Type::Closure(sig)),
            ArgConv::None
        );
    }
}
