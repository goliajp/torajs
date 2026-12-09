//! A static field's class-object entry as a cell over its `__sf_` slot
//! (`ast::desugar_classes_statics::reached`): one storage behind `C.n`
//! and the class object's own property.

use crate::ast::{Ast, Expr, ExprId};
use crate::ssa::GlobalTarget;
use crate::ssa::{InstKind, Module, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// torajs-meta `__torajs_class_static_field_bind(tag, name, slot, kind)`.
const STATIC_FIELD_BIND: &str = "__torajs_class_static_field_bind";

/// Declare [`STATIC_FIELD_BIND`], which the intrinsic table does not
/// carry, in a program with a slot to bind: a declaration takes a
/// module function index, so a program without one keeps its bytes.
pub(crate) fn declare(ast: &Ast, module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    if ast.static_field_cell_slots.is_empty() {
        return;
    }
    crate::ssa_lower_synthesize_main::declare_intrinsic(
        module,
        fn_table,
        STATIC_FIELD_BIND,
        &[Type::I64, Type::Str, Type::Ptr, Type::I64],
        Type::Void,
    );
}

/// Define the class object's own entry for the static field whose slot
/// is `slot`: a cell over that data global when the program can reach
/// the class object and the slot has a global home a cell can read
/// ([`try_bind`]), else a copy of the slot's current value.
pub(super) fn define(ctx: &mut LowerCtx<'_>, tag: u32, name_op: Operand, slot: ExprId) {
    if try_bind(ctx, tag, name_op, slot) {
        return;
    }
    // by the slot's type: a heap slot of a field declared without an
    // initializer holds its undefined spelling, which is `undefined`
    // on the class object too
    let (vtag, vvalue) = ctx.lower_to_tag_value(slot);
    let define = ctx.intrinsics.static_field_define;
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::call(
            define,
            vec![Operand::ConstI64(i64::from(tag)), name_op, vtag, vvalue],
        ),
    );
}

/// The cell half of [`define`]; answers false, emitting nothing, where
/// it does not apply.
fn try_bind(ctx: &mut LowerCtx<'_>, tag: u32, name_op: Operand, slot: ExprId) -> bool {
    let Expr::Ident(slot) = ctx.ast.get_expr(slot) else {
        return false;
    };
    if !ctx.ast.static_field_cell_slots.contains(slot) {
        return false;
    }
    let Some(kind) = (ctx.globals.get(slot.as_str()))
        .and_then(crate::ssa_lower_stmt_let_decl_global::global_cell_kind)
    else {
        return false;
    };
    let slot = slot.clone();
    let ptr = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::GlobalRef(GlobalTarget::Data(slot)),
        Type::Ptr,
        None,
    );
    let bind = ctx
        .fn_table
        .kernel(STATIC_FIELD_BIND)
        .expect("declared with its kernel");
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::call(
            bind,
            vec![
                Operand::ConstI64(i64::from(tag)),
                name_op,
                Operand::Value(ptr),
                Operand::ConstI64(kind),
            ],
        ),
    );
    true
}
