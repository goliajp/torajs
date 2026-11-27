//! The face an array iteration lane calls its callback through.
//!
//! A typed array whose alias escaped into the `any` world, and an
//! `any[]`, hand the callback `any` elements; a reducer seeded with an
//! `any` value hands it an `any` accumulator. A callback whose
//! parameter there is a typed slot would bind such a value converted on
//! the direct call; through its boxed entry the adapter's tag test runs
//! the typed body on a fitting value and hands any other to the
//! all-`any` twin (§10.2.1.3 binds an argument as it is), which the
//! check pipeline mints for these callbacks
//! (`check_monomorph_any_widen::struct_escape::escaped_cb`). The twin
//! may answer in any kind, so such a lane reads the answer as `any`.

use crate::ast::argv_face_callback::lane_fills::{Fill, lane_fills};
use crate::ast::{Expr, ExprId};
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_arr_ho_slots::resolve_acc_ty;

/// Is `cb` read out of a slot of the face census, whose own calls ride
/// the boxed entry? Such a slot may hold a function of another face, or
/// a callable that is no closure cell at all (a Proxy over a function,
/// a class object, stored as it is from an `any` value): it has no
/// entry word to jump to, and the variadic kernel the argv face calls
/// through takes that value's own [[Call]].
pub(crate) fn census_callback(ctx: &LowerCtx<'_>, cb: ExprId, fn_ty: Type) -> bool {
    matches!(fn_ty, Type::Closure(_)) && census_read(ctx, ctx.peel_as_wrappers(cb))
}

fn census_read(ctx: &LowerCtx<'_>, e: ExprId) -> bool {
    let census = &ctx.ast.face_slots;
    match ctx.ast.get_expr(e) {
        Expr::Ident(n) => crate::ssa_lower_call_closure_local::boxed_entry_binding(ctx, n),
        Expr::Member { obj, name } => {
            crate::ssa_lower_call_struct_method_dispatch::field_sig::is_face_slot_field(
                ctx, *obj, name,
            )
        }
        Expr::Index { obj, .. } => ctx
            .expr_types
            .get(obj)
            .is_some_and(|t| crate::check::face_slots::elem_hit(census, t)),
        Expr::Call { callee, .. } => {
            !census.rets.is_empty()
                && crate::check::face_slots::ret_bodies(ctx.expr_types, ctx.ast, *callee)
                    .iter()
                    .any(|g| census.rets.contains(g))
        }
        &Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => census_read(ctx, then_branch) || census_read(ctx, else_branch),
        &Expr::Nullish { lhs, rhs } => census_read(ctx, lhs) || census_read(ctx, rhs),
        _ => false,
    }
}

/// The callback type, argv-face flag and accumulator type of the
/// `map` / `filter` / `forEach` / `reduce` / `reduceRight` lane over an
/// `src_ty` array; `seed` is a reducer's lowered
/// initialValue. The accumulator argument is what the slot the
/// declared return picks holds.
pub(crate) fn cb_face(
    ctx: &mut LowerCtx<'_>,
    cb: ExprId,
    fn_ty: Type,
    src_ty: Type,
    method: &str,
    seed: &Option<Operand>,
) -> (Type, bool, Type) {
    let elem = src_elem(ctx, src_ty);
    let reduce = matches!(method, "reduce" | "reduceRight");
    let acc = |ctx: &LowerCtx<'_>, t| resolve_acc_ty(ctx, t, elem, reduce, seed);
    // a `=> void` callback that may hold a function returning a value
    // hands it back only through its boxed entry
    // (`check_type_of_call::fn_slot_ret::void_cb_value`)
    if method == "map"
        && matches!(fn_ty, Type::Closure(_))
        && ctx.ast.face_slots.ret_any.contains(&cb)
    {
        return (fn_ty, true, acc(ctx, fn_ty));
    }
    let acc_arg = acc(ctx, fn_ty);
    let (face, argv) = iter_face(ctx, method, cb, fn_ty, src_ty, acc_arg);
    (face, argv, acc(ctx, face))
}

/// [`iter_face`] for `Array.from(src, cb)`. Only an array source can
/// hand a typed callback slot any elements; a Set / Map / iterator
/// source materializes as `Arr<Any>` without being one, and keeps the
/// face a callback reading `arguments` takes.
pub(crate) fn from_face(
    ctx: &mut LowerCtx<'_>,
    args: &[ExprId],
    fn_ty: Type,
    src_ty: Type,
) -> (Type, bool) {
    if matches!(
        ctx.expr_types.get(&args[0]),
        Some(crate::check::Type::Array(_))
    ) {
        return iter_face(ctx, "from", args[1], fn_ty, src_ty, Type::Any);
    }
    (fn_ty, plain_argv_face(ctx, args[1], fn_ty))
}

/// The comparator face of `sort` / `toSorted` over an `src_ty` array:
/// the comparator type (none without a comparator) and the argv flag.
pub(crate) fn sort_face(
    ctx: &mut LowerCtx<'_>,
    method: &str,
    args: &[ExprId],
    cmp_ty: Option<Type>,
    src_ty: Type,
) -> (Option<Type>, bool) {
    match (args.first(), cmp_ty) {
        (Some(&a0), Some(t)) => {
            let (t, argv) = iter_face(ctx, method, a0, t, src_ty, Type::Any);
            (Some(t), argv)
        }
        _ => (cmp_ty, false),
    }
}

/// The face of the `method` lane calling `cb` over an `src_ty` array,
/// with `acc` as the accumulator argument of a reducer.
pub(crate) fn iter_face(
    ctx: &mut LowerCtx<'_>,
    method: &str,
    cb: ExprId,
    fn_ty: Type,
    src_ty: Type,
    acc: Type,
) -> (Type, bool) {
    let elem = src_elem(ctx, src_ty);
    let fills: Vec<Type> = (lane_fills(method).iter())
        .map(|f| match f {
            Fill::Acc => acc,
            Fill::Elem => elem,
            Fill::Index => Type::I64,
            Fill::Array => src_ty,
        })
        .collect();
    lane_face(ctx, cb, fn_ty, &fills)
}

fn src_elem(ctx: &LowerCtx<'_>, src_ty: Type) -> Type {
    match src_ty {
        Type::Arr(id) => ctx.arr_layouts[id.0 as usize],
        _ => Type::Any,
    }
}

/// The one decision of how a lane calls `cb`, whose arguments are of
/// the `fills` types, position by position. When an argument may meet
/// a parameter with no typed repr to pass ([`any_meets_typed`]) the
/// call takes the boxed entry. When that entry may hand the call to the
/// twin, the answer is read as the box it comes back in
/// (`d.map(v => v + 1)` on a "5" element answers "51"; a string a
/// reducer declared to return a number answers is no number).
/// Otherwise the callback keeps its face, and takes the argv face only
/// when it reads `arguments` or sits in the face census.
pub(crate) fn lane_face(
    ctx: &mut LowerCtx<'_>,
    cb: ExprId,
    fn_ty: Type,
    fills: &[Type],
) -> (Type, bool) {
    let plain = plain_argv_face(ctx, cb, fn_ty);
    let Type::Closure(sig) = fn_ty else {
        return (fn_ty, plain);
    };
    // an argv-face callback's signature leads with the argv pointer
    if crate::ast::argv_face_callback::lane_takes_argv_face(ctx.ast, cb) {
        return (fn_ty, true);
    }
    let (params, ret) = ctx.fn_sigs[sig.0 as usize].clone();
    let callee = callee(ctx, cb);
    let hit = (fills.iter().zip(&params)).any(|(a, p)| any_meets_typed(ctx, *a, *p, callee));
    if !hit {
        return (fn_ty, plain);
    }
    if !callee.twin || matches!(ret, Type::Any | Type::Void) {
        return (fn_ty, true);
    }
    let any_ret = crate::ssa_lower_interners::intern_fn_sig(ctx.fn_sigs, params, Type::Any);
    (Type::Closure(any_ret), true)
}

fn plain_argv_face(ctx: &LowerCtx<'_>, cb: ExprId, fn_ty: Type) -> bool {
    crate::ast::argv_face_callback::lane_takes_argv_face(ctx.ast, cb)
        || census_callback(ctx, cb, fn_ty)
}

/// What the lane statically knows of the lifted closures `cb` may be.
#[derive(Clone, Copy)]
pub(crate) struct Callee {
    /// every one has a boxed entry
    boxed: bool,
    /// one has an all-`any` twin its boxed entry may hand a call to
    twin: bool,
}

/// Can an `actual` argument meet the parameter slot `param` with no
/// typed repr to pass? An `any` value meeting a scalar or function slot
/// takes the boxed entry when there is one: its tag test runs the typed
/// body on a fitting value and hands any other to the twin (no run-time
/// test proves a value is a function of a slot's signature, so a
/// function slot always hands it over, `build_reroute`). A struct slot
/// has no conversion to bind, and takes the entry whatever is known of
/// it. Any other typed slot (an array) takes it when a twin stands
/// behind it, which only an iteration that hands `any` values to the
/// callback mints. An `any[]` meeting an element-typed array slot takes
/// it too.
pub(crate) fn any_meets_typed(ctx: &LowerCtx<'_>, actual: Type, param: Type, cb: Callee) -> bool {
    match (actual, param) {
        (Type::Any, Type::Any) => false,
        (Type::Any, Type::Obj(_)) => true,
        (
            Type::Any,
            Type::F64
            | Type::I64
            | Type::I32
            | Type::Bool
            | Type::Str
            | Type::Closure(_)
            | Type::FnSig(_),
        ) => cb.boxed,
        (Type::Any, _) => cb.boxed && cb.twin,
        (Type::Arr(a), Type::Arr(p)) => {
            ctx.arr_layouts[a.0 as usize] == Type::Any && ctx.arr_layouts[p.0 as usize] != Type::Any
        }
        _ => false,
    }
}

/// The boxed entries and twins of what `cb` may be. A binding names
/// every lifted closure it may hold.
fn callee(ctx: &LowerCtx<'_>, cb: ExprId) -> Callee {
    let one = |n: &String| {
        ctx.fn_table
            .get(n)
            .is_some_and(|f| ctx.boxed_entries.contains_key(f))
    };
    let twin = |n: &String| {
        crate::ssa_lower_boxed_entry::twin_adapter_of(ctx.ast, ctx.fn_table, ctx.boxed_entries, n)
            .is_some()
    };
    let fns: &[String] = match ctx.ast.get_expr(cb) {
        Expr::Closure { fn_name, .. } => std::slice::from_ref(fn_name),
        Expr::Ident(name) if !ctx.locals.contains_key(name) && ctx.fn_table.contains_key(name) => {
            std::slice::from_ref(name)
        }
        Expr::Ident(_) => ctx.num_f64_slots.bound_closures(cb),
        _ => &[],
    };
    Callee {
        boxed: !fns.is_empty() && fns.iter().all(one),
        twin: fns.iter().any(twin),
    }
}

/// A promoted callback is either the inline Closure itself or a
/// knife-2 variable-routed binding (`fnexpr_recv_locals`) — both
/// native ABIs carry the leading `__this`; missing the Ident shape
/// ran the loop with shifted args (rotation 260). Only the methods
/// whose loop threads a receiver count: map / filter / forEach take
/// the §23.1.3 thisArg, and reduce / reduceRight (RFC 20260905
/// residue 1) take undefined — §23.1.3.24 calls the reducer with no
/// receiver, but a promoted reducer still owns the leading slot, and
/// leaving it out fed the accumulator into it.
pub(super) fn promoted_callback(ctx: &LowerCtx<'_>, cb: ExprId, method: &str) -> bool {
    let promoted = matches!(ctx.ast.get_expr(cb),
        Expr::Closure { fn_name, .. } if ctx.ast.fnexpr_recv_fns.contains(fn_name))
        || ctx.ast.is_fnexpr_recv_use(cb);
    promoted
        && matches!(
            method,
            "map" | "filter" | "forEach" | "reduce" | "reduceRight"
        )
}
