//! The `undefined` values a call pads its missing trailing arguments
//! with.

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// Pad the trailing parameters the call omits (§10.2.1.4: they bind
/// `undefined`). check.rs's `arity_pad_count` recorded the missing
/// count for this Call ExprId iff every missing parameter can hold
/// undefined. Shared by the indirect arms — a CallIndirect whose argv
/// is shorter than its signature reads garbage registers in the callee
/// (RC-4 arguments-object SIGSEGV).
///
/// `params` is the callee's parameter list as far as the lane knows it
/// (empty when it knows none): the missing ones are its last entries,
/// whatever prefix (env, argc, receiver) the lane's ABI carries.
pub(crate) fn pad_trailing_undef(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    params: &[Type],
    argv: &mut Vec<Operand>,
) {
    let pad_n = match ctx.arity_pad_count.get(&eid).copied() {
        Some(n) if n > 0 => n,
        _ => return,
    };
    match params.len().checked_sub(pad_n) {
        Some(_) => pad_undef_tail(ctx, params, pad_n, argv),
        None => {
            // with no parameter list only the ANY_UNDEF box can be
            // spelled; a pointer slot handed it would read the box's
            // bits as an address
            assert!(
                !pads_pointer_slot(ctx, eid, pad_n),
                "ssa-lower: a call pads an optional pointer parameter of a callee with no known signature"
            );
            for _ in 0..pad_n {
                let v = any_undef(ctx);
                argv.push(v);
            }
        }
    }
}

/// Push `undefined` for each of the last `n` of `params`, each in its
/// slot's representation ([`undef_for`]) — for arms that find the
/// missing count themselves (struct-method dispatch reads it in
/// `try_lower`; a rest-taking sibling call pads the fixed positions
/// before its packed tail).
pub(crate) fn pad_undef_tail(
    ctx: &mut LowerCtx<'_>,
    params: &[Type],
    n: usize,
    argv: &mut Vec<Operand>,
) {
    for &p in &params[params.len() - n..] {
        let v = undef_for(ctx, p);
        argv.push(v);
    }
}

/// `undefined` in the representation of a parameter of type `p`: a
/// pointer slot that spells it with an undefined cell (an optional
/// function, string, array or object parameter) takes that cell, as an
/// explicit `undefined` argument does (`emit_arg_conv`); every other
/// slot takes the ANY_UNDEF box.
fn undef_for(ctx: &mut LowerCtx<'_>, p: Type) -> Operand {
    ctx.str_undef_sentinel_for(p)
        .unwrap_or_else(|| any_undef(ctx))
}

/// Whether the checker's view of the callee leaves one of the call's
/// `pad_n` missing positions to a pointer-shaped optional parameter.
fn pads_pointer_slot(ctx: &LowerCtx<'_>, eid: ExprId, pad_n: usize) -> bool {
    use crate::check::Type as T;
    let Expr::Call { callee, args } = ctx.ast.get_expr(eid) else {
        return false;
    };
    let Some(T::Function(ps, _)) = ctx.expr_types.get(callee) else {
        return false;
    };
    ps.iter().skip(args.len()).take(pad_n).any(|t| {
        matches!(t, T::Nullable(inner, _) if matches!(
            inner.as_ref(),
            T::Function(..) | T::String | T::Array(_) | T::Struct(_) | T::ClassRef(_)
        ))
    })
}

fn any_undef(ctx: &mut LowerCtx<'_>) -> Operand {
    let undef_box = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BoxAny(5, Operand::ConstI64(0)),
        Type::Any,
        None,
    );
    Operand::Value(undef_box)
}
