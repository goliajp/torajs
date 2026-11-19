//! `__torajs_field_define(this, key, init)` — DefineField (§7.3.33) of
//! a public instance field onto an exotic builtin cell, which the class
//! desugar emits for a class on an exotic chain
//! (`ast::desugar_classes_exotic_fields`).
//!
//! CreateDataPropertyOrThrow is `Object.defineProperty` with the
//! descriptor `{value, writable: true, enumerable: true, configurable:
//! true}` that throws on refusal, so it takes the compile-time literal
//! descriptor's road: the dynobj define kernel, which runs the cell's own
//! [[DefineOwnProperty]], with no descriptor object built.

use crate::ast::{Expr, ExprId};
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

use super::DefineKey;

/// value present, writable / enumerable / configurable present and true
const DATA_FIELD_FLAGS: i64 = (1 << 6) | (1 << 5) | (1 << 4) | (1 << 3) | 0b111;

pub(crate) fn try_lower_field_define(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    let [recv, key, init] = *args else {
        return None;
    };
    let ast = ctx.ast;
    let receiver_ident = match ast.get_expr(recv) {
        Expr::Ident(n) => Some(n.clone()),
        _ => None,
    };
    let key = match ast.get_expr(key) {
        Expr::String(w) => DefineKey::Name(w),
        _ => DefineKey::Expr(key),
    };
    let obj_op = ctx.lower_expr(recv);
    let obj_ty = ctx.operand_ty(&obj_op);
    super::literal::emit_define_dynobj(
        ctx,
        obj_op,
        &obj_ty,
        &key,
        &receiver_ident,
        Some(init),
        DATA_FIELD_FLAGS,
    );
    Some(Operand::ConstI64(0))
}
