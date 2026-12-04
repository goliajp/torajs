//! The receiver a higher-order lane hands its callback: the §23.1.3
//! thisArg, by the callback's static shape or behind the runtime gate.

use crate::ast::{Expr, ExprId};
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;

/// The boxed receiver a lane passes ahead of the callback's spec
/// arguments. Either way it leads the lane's argument list and sits
/// outside the callback's sig (`sig_skip` 1).
#[derive(Clone, Copy)]
pub(crate) struct HofRecv {
    pub(crate) op: Operand,
    /// The callback is not statically promoted: `Some` holds the cell's
    /// receiver-first test, read once ahead of the lane's loop. A plain
    /// cell takes the native call without the receiver, a flagged one
    /// takes it through the gate (`call_gated`). The
    /// loop never changes the answer, so `loop_unswitch` runs one copy
    /// of the loop per answer and the step pays no test. `None`: the
    /// native entry itself takes the receiver as `__this`.
    pub(crate) gate: Option<Operand>,
}

/// What [`lower_hof_this`] hands a lane: the receiver, and the thisArg
/// temp with its throw-path token, both released after the loop.
pub(crate) struct HofThis {
    pub(crate) recv: Option<HofRecv>,
    pub(crate) temp: Option<(ExprId, Operand)>,
    pub(crate) tok: Option<usize>,
}

impl HofThis {
    /// The normal-path release, after the loop.
    pub(crate) fn release(self, ctx: &mut LowerCtx<'_>) {
        ctx.unpark_owned_temp(self.tok);
        if let Some((t, op)) = self.temp {
            ctx.release_owned_temp(t, &op);
        }
    }
}

/// Can a callback the lane does not resolve statically (an element, a
/// param, an alias) hold a promoted fn-expr? Only a closure value, and
/// only in a program that has one.
fn unresolved_cb(ctx: &LowerCtx<'_>, cb: ExprId, fn_ty: Type) -> bool {
    !ctx.ast.fnexpr_recv_fns.is_empty()
        && matches!(fn_ty, Type::Closure(_))
        && match ctx.ast.get_expr(cb) {
            Expr::Closure { .. } => false,
            Expr::Ident(n) => ctx.locals.contains_key(n) || !ctx.fn_table.contains_key(n),
            _ => true,
        }
}

/// The receiver test of an unresolved callback `fn_val`, read where the
/// lane stands: ahead of its loop.
fn gate_of(ctx: &mut LowerCtx<'_>, cb: ExprId, fn_val: Operand, fn_ty: Type) -> Option<Operand> {
    unresolved_cb(ctx, cb, fn_ty).then(|| super::emit_recv_first_test(ctx, &fn_val))
}

/// The receiver of a higher-order lane whose callback is `args[cb]`
/// (lowered to `fn_val`) and whose thisArg is `args[cb + 1]`, lowered
/// after the callback and before the trailing args, which lower here for
/// effect (argument order). A promoted callback (the inline Closure, or a
/// binding in `fnexpr_recv_locals`) takes the thisArg as its leading
/// boxed `__this` arg; an unresolved one takes it behind the gate. Either
/// takes `undefined` when it is absent (§23.1.3 `Call(callbackfn,
/// thisArg, …)`). `box_to_any` is a pure encoding, so an owned-shape
/// thisArg keeps its stake in the returned temp, parked before the
/// trailing args lower: one of them may throw.
pub(crate) fn lower_hof_this(
    ctx: &mut LowerCtx<'_>,
    args: &[ExprId],
    cb: usize,
    fn_val: Operand,
    fn_ty: Type,
) -> HofThis {
    let promoted = matches!(ctx.ast.get_expr(args[cb]),
        Expr::Closure { fn_name, .. } if ctx.ast.fnexpr_recv_fns.contains(fn_name))
        || ctx.ast.is_fnexpr_recv_use(args[cb]);
    let gate = if promoted {
        None
    } else {
        gate_of(ctx, args[cb], fn_val, fn_ty)
    };
    let mut out = HofThis {
        recv: None,
        temp: None,
        tok: None,
    };
    match args.get(cb + 1) {
        Some(&t) if promoted || gate.is_some() => {
            let op = ctx.lower_expr(t);
            let boxed = ctx.box_to_any_from_expr(t, op);
            out.tok = ctx.park_owned_temp(t, &op);
            out.temp = Some((t, op));
            out.recv = Some(HofRecv { op: boxed, gate });
        }
        None if promoted || gate.is_some() => out.recv = Some(undef_recv(ctx, gate)),
        _ => {}
    }
    let lowered = cb + if out.temp.is_some() { 2 } else { 1 };
    for &a in args.iter().skip(lowered) {
        let _ = ctx.lower_expr(a);
    }
    out
}

/// The receiver of a callback the spec calls with `undefined` (the
/// reducer, §23.1.3.24; a sort comparator, §23.1.3.30.2): a promoted
/// callback's native `__this`, or the gate of an unresolved one.
pub(crate) fn undef_hof_recv(
    ctx: &mut LowerCtx<'_>,
    cb: ExprId,
    fn_val: Operand,
    fn_ty: Type,
    promoted: bool,
) -> Option<HofRecv> {
    let gate = if promoted {
        None
    } else {
        Some(gate_of(ctx, cb, fn_val, fn_ty)?)
    };
    Some(undef_recv(ctx, gate))
}

fn undef_recv(ctx: &mut LowerCtx<'_>, gate: Option<Operand>) -> HofRecv {
    let undef = crate::ssa_lower_call_arr_ho_loop::emit_undef_any_box(ctx);
    HofRecv {
        op: Operand::Value(undef),
        gate,
    }
}

/// The indirect call of a lane's callback with `args` led by `recv`'s
/// box when there is one (the devirt and argv-face calls take the
/// receiver as `sig_skip` 1 either way).
pub(crate) fn call_hof_cb(
    ctx: &mut LowerCtx<'_>,
    fn_val: Operand,
    fn_ty: Type,
    args: Vec<Operand>,
    recv: Option<&HofRecv>,
    spec_argc: i64,
) -> (crate::ssa::ValueId, crate::ssa::CallGroup) {
    match recv.and_then(|r| r.gate) {
        Some(is_recv) => call_gated(ctx, fn_val, fn_ty, args, is_recv, spec_argc),
        None => ctx.call_fn_value(fn_val, fn_ty, args, usize::from(recv.is_some()), spec_argc),
    }
}

/// `call_fn_value` for a callback whose receiver is gated (the cell's
/// test `is_recv`): `args[0]` is the boxed thisArg, outside the sig. A
/// plain cell takes the native call without it; a cell flagged
/// receiver-first takes it through the runtime gate (§23.1.3
/// `Call(callbackfn, thisArg, …)`).
fn call_gated(
    ctx: &mut LowerCtx<'_>,
    fn_val: Operand,
    fn_ty: Type,
    mut args: Vec<Operand>,
    is_recv: Operand,
    spec_argc: i64,
) -> (crate::ssa::ValueId, crate::ssa::CallGroup) {
    let gate = Some((args.remove(0), is_recv));
    let (args, drops) = ctx.materialize_call_args(fn_ty, args, 0);
    let ret = ctx.call_fn_value_raw(fn_val, fn_ty, args, 0, spec_argc, gate);
    for (d, ty) in drops {
        ctx.emit_drop_value(d, ty);
    }
    ret
}
