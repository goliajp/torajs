//! The reflection a function reaches through its kind: its
//! `constructor` and its [[Prototype]]. Moved from
//! `ssa_lower_member_typed_props.rs` (the Closure-typed `constructor`
//! read) and `ssa_lower_call_object_get_prototype_of.rs` (the static
//! receivers that name a top-level function), bodies verbatim.

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// `obj.constructor` on a function-typed receiver; `None` leaves every
/// other read to the caller's fall-through.
pub(crate) fn try_lower_read(
    ctx: &mut LowerCtx<'_>,
    obj_val: Operand,
    obj_ty: &Type,
    name: &str,
) -> Option<Operand> {
    // RFC 20260721 刀 4 — `fun.constructor` on a Closure-typed
    // receiver: flavor-keyed at runtime (async cell →
    // %AsyncFunction%, else %Function%; own expando shadows inside
    // the kernel). The interned cells are immortal, box is rc-free.
    if matches!(obj_ty, Type::Closure(_)) && name == "constructor" {
        let cur_block = ctx.cur_block;
        let v = ctx.f.append_inst(
            cur_block,
            InstKind::Call(ctx.intrinsics.closure_ctor_value, vec![obj_val]),
            Type::Any,
            None,
        );
        return Some(Operand::Value(v));
    }
    None
}

/// `Object.getPrototypeOf(arg)` when `arg` names a top-level function
/// (or a generator factory); `None` leaves every other receiver to the
/// runtime classifier.
pub(crate) fn proto_of_decl(ctx: &mut LowerCtx<'_>, arg: ExprId) -> Option<Operand> {
    // RFC 20260713 blade 5 cut 4 — a generator factory fn as the
    // receiver: `Object.getPrototypeOf(g)` answers the
    // %GeneratorFunction.prototype% / %AsyncGeneratorFunction
    // .prototype% intrinsic singleton per §27.3 (compile-time
    // resolved from the factory name; the fn value itself is never
    // materialized).
    if let Expr::Ident(fn_name) = ctx.ast.get_expr(arg)
        && ctx.ast.generator_factory_classes.contains_key(fn_name)
    {
        let kind: i64 = if ctx.ast.async_generator_fns.contains(fn_name) {
            1
        } else {
            0
        };
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Call(ctx.intrinsics.genfn_proto, vec![Operand::ConstI64(kind)]),
            Type::Any,
            None,
        );
        return Some(Operand::Value(v));
    }
    // Ordinary top-level fn receiver — §10.2 a function's
    // [[Prototype]] is %Function.prototype% (builtin-proto tag 13),
    // mirroring the runtime classifier's Tag::Closure answer. Bare
    // fn idents lower to non-refcounted FnSig operands, which used
    // to fall through to the null arm.
    if let Expr::Ident(fn_name) = ctx.ast.get_expr(arg)
        && ctx.fn_table.contains_key(fn_name)
    {
        let proto = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Call(
                ctx.intrinsics.get_builtin_prototype,
                vec![Operand::ConstI64(13)],
            ),
            Type::Ptr,
            None,
        );
        // Owned box off the borrowed singleton slot — the consumer's
        // drop balances (see any_boxed_builtin_proto's twin note).
        ctx.emit_rc_inc(Operand::Value(proto));
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::BoxAny(4, Operand::Value(proto)),
            Type::Any,
            None,
        );
        return Some(Operand::Value(v));
    }
    None
}
