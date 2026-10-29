//! The `undefined` values a call pads its missing trailing arguments
//! with.

use crate::ast::ExprId;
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
        Some(from) => {
            for &p in &params[from..] {
                let v = undef_for(ctx, p);
                argv.push(v);
            }
        }
        None => pad_undef_n(ctx, pad_n, argv),
    }
}

/// `undefined` in the representation of a parameter of type `p`: a
/// pointer slot that spells it with an undefined cell (an optional
/// `F` parameter, bare-function or closure) takes that cell, as an
/// explicit `undefined` argument does (`emit_arg_conv`); every other
/// slot takes the ANY_UNDEF box.
fn undef_for(ctx: &mut LowerCtx<'_>, p: Type) -> Operand {
    ctx.str_undef_sentinel_for(p)
        .unwrap_or_else(|| any_undef(ctx))
}

/// Emit `n` ANY_UNDEF boxes onto `argv` — the count-known half of
/// [`pad_trailing_undef`], for arms that resolve the pad count from
/// `arity_pad_count` themselves before dropping the call ExprId
/// (struct-method dispatch resolves it in `try_lower`; its emit
/// helpers are shared with fixed-arity accessor callers that pad 0).
pub(crate) fn pad_undef_n(ctx: &mut LowerCtx<'_>, n: usize, argv: &mut Vec<Operand>) {
    for _ in 0..n {
        let v = any_undef(ctx);
        argv.push(v);
    }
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
