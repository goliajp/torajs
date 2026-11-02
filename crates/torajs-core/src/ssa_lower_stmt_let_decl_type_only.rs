//! A declaration whose initializer only types its slot
//! ([`crate::ast::Ast::type_only_inits`]): an assignment elsewhere runs
//! that initializer, so the declaration binds the name and runs nothing.
//!
//! Until the assignment stores, the binding holds undefined. Every read
//! that can come first answers through a flag of its own, so the value
//! the slot starts with is never read; it is the width's undefined cell
//! where there is one, which every drop station passes over.

use crate::ast::{Expr, ExprId};
use crate::check_type_of_object_lit::spread_omit_set;
use crate::num_width::SlotKey;
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_parse_type::parse_type;

pub(crate) fn declare(
    ctx: &mut LowerCtx,
    name: &str,
    type_ann: Option<&String>,
    init: ExprId,
    mutable: bool,
) {
    // a top-level binding a function reaches is its data global already
    if ctx.is_main_fn && ctx.scope_stack.len() == 1 && ctx.globals.contains_key(name) {
        return;
    }
    // unannotated, the slot takes the type the checker gave the
    // initializer, spelled as an annotation would be
    let checked = ctx
        .expr_types
        .get(&init)
        .unwrap_or_else(|| panic!("type-only initializer of `{name}` was never checked"));
    let inferred = crate::check::type_to_ann(checked);
    let ann = type_ann.unwrap_or(&inferred);
    let (ty, layout_follows_value) =
        crate::ssa_lower_stmt_let_decl_general::initial_let_ty(ctx, name, Some(ann), init, mutable);
    let ty = if layout_follows_value {
        literal_layout(ctx, &inferred, init)
    } else {
        ty
    };
    let undefined = ctx
        .str_undef_sentinel_for(ty)
        .unwrap_or(Operand::ConstPtrNull);
    let depth = ctx.scope_stack.len() - 1;
    crate::ssa_lower_stmt_let_decl_general::bind_let_slot(
        ctx, name, ty, undefined, false, false, depth,
    );
}

/// The layout a literal with accessor slots interns when it runs. A
/// declaration that lowers its initializer reads it off the lowered
/// value; this one lowers nothing, so it spells it from the checker's
/// type of the literal by the rules the literal's own lowering follows
/// (`spell`).
fn literal_layout(ctx: &mut LowerCtx, inferred: &str, init: ExprId) -> Type {
    let parsed = parse_type(
        Some(inferred),
        ctx.aliases,
        ctx.arr_layouts,
        ctx.fn_sigs,
        ctx.generic_struct_decls,
        ctx.struct_layouts,
        ctx.inst_memo,
    );
    spell(ctx, parsed, init)
}

/// The type the lowering gives `expr`, a value of the checker's type
/// `parsed`. In an object literal, a closure field takes the closure
/// value it holds (a getter or setter reading `this` takes a receiver
/// the checker's spelling of it does not show), a nested literal is
/// spelled the same way, and an integral number field the literal's
/// alias class proves may hold an f64 widens (`apply_w4_widen`). An
/// array literal's slot is its first element's, widened the same way
/// (`compute_elem_ty`). Anything else keeps the parsed type.
fn spell(ctx: &mut LowerCtx, parsed: Type, expr: ExprId) -> Type {
    let ast = ctx.ast;
    let key = SlotKey::Anon(expr.0);
    match (parsed, ast.get_expr(expr)) {
        (Type::Obj(sid), Expr::ObjectLit { fields }) => {
            if fields.iter().any(|(k, _)| spread_omit_set(k).is_some()) {
                return parsed;
            }
            let mut layout = ctx.struct_layouts[sid.0 as usize].clone();
            for (k, ty) in layout.iter_mut() {
                let Some((_, v)) = fields.iter().rev().find(|(n, _)| n == k) else {
                    continue;
                };
                *ty = match ast.get_expr(*v) {
                    Expr::Closure { fn_name, .. } => {
                        crate::ssa_lower_closure::closure_value_ty(ctx, fn_name)
                    }
                    _ => spell(ctx, *ty, *v),
                };
                if *ty == Type::I64 && ctx.num_f64_slots.field_is_f64(&key, k.clone()) {
                    *ty = Type::F64;
                }
            }
            Type::Obj(crate::ssa_lower_container_width::intern_struct_layout(
                ctx.struct_layouts,
                layout,
            ))
        }
        (Type::Arr(aid), Expr::Array(elements)) => {
            let first = match elements.first().map(|e| ast.get_expr(*e)) {
                Some(Expr::Spread { .. }) | None => return parsed,
                Some(_) => elements[0],
            };
            let elem = match ctx.arr_layouts.get(aid.0 as usize).copied() {
                Some(Type::Inline(sid)) => Type::Obj(sid),
                Some(t) => t,
                None => return parsed,
            };
            let mut elem = spell(ctx, elem, first);
            if elem == Type::I64 && ctx.num_f64_slots.elem_is_f64(&key) {
                elem = Type::F64;
            }
            Type::Arr(crate::ssa_lower_interners::intern_arr_layout(
                ctx.arr_layouts,
                elem,
            ))
        }
        _ => parsed,
    }
}
