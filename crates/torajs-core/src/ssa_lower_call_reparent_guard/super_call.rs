//! A statically bound `super.m(…)` under the class-touched guard.
//!
//! The class desugar binds `super.m(args)` to the nearest ancestor's
//! body, `__cm_<owner>__m(this, args)`, which is what §13.3.7's
//! [[Get]] on the HomeObject's prototype answers until a program
//! writes a prototype on the parent's chain. In a program that watches
//! its class prototypes the call first tests the parent's slot in the
//! class-touched table; raised, it reads `m` off the parent's
//! prototype with `this` as the receiver (§13.3.7.3, §10.1.8.1),
//! evaluates the arguments, and calls the answer with `this`
//! (§13.3.6.1 EvaluateCall). A program that sets a prototype after its
//! creation never reaches this: its super sites read the base at run
//! time already (`super_home_dynamic`).

use super::guard::Guard;
use crate::ast::desugar_classes_generic_twin::SuperFace;
use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// Lower call `eid` under the guard when it is a statically bound
/// `super.m(…)` whose parent class sits in the registry; `None`
/// leaves it to the dispatcher.
pub(super) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let site = ctx.ast.super_static_sites.get(&eid)?;
    if site.face != SuperFace::Call
        || ctx.ast.eval_unit_classes.contains(&site.parent)
        || !matches!(ctx.ast.get_expr(callee), Expr::Ident(n) if n.starts_with("__cm_"))
    {
        return None;
    }
    // the base is the parent's registered prototype; a class past the
    // registry has none to read
    let tag = *ctx.class_name_to_tag.get(&site.parent)?;
    if tag as usize >= torajs_abi::dynobj::CLASS_TOUCHED_ANY {
        return None;
    }
    let (&this_eid, user_args) = args.split_first()?;
    if user_args
        .iter()
        .any(|a| matches!(ctx.ast.get_expr(*a), Expr::Spread { .. }))
    {
        return None;
    }
    let name = site.name.clone();
    let guard = Guard {
        touched: Some(tag),
        reparent: false,
        shadow: None,
    };
    Some(super::split_join(
        ctx,
        &Operand::ConstPtrNull,
        guard,
        |ctx| crate::ssa_lower_call::dispatch(ctx, eid, callee, args),
        |ctx| read_then_call(ctx, tag, &name, this_eid, user_args),
    ))
}

/// `super.name(user_args…)` off the prototype of class `tag`: the
/// receiver-aware read, the arguments, then the call with `this`.
/// Answers the OWNED Any.
fn read_then_call(
    ctx: &mut LowerCtx<'_>,
    tag: u32,
    name: &str,
    this_eid: ExprId,
    user_args: &[ExprId],
) -> Operand {
    let this_op = ctx.lower_expr(this_eid);
    let this_box = ctx.box_to_any(this_op);
    // never 0 here: `try_lower` admits only a tag inside the registry,
    // and the module prologue registers every declared class's
    // prototype under its tag before any user code runs
    // (`ast::class_globals_register`); a 0 would read as no base object
    let raw = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.proto_cell_raw,
            vec![Operand::ConstI64(i64::from(tag))],
        ),
        Type::I64,
        None,
    );
    let base = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::IntToPtr(Operand::Value(raw)),
        Type::Any,
        None,
    );
    let key = ctx.intern_string_literal(name);
    let key_box = ctx.box_to_any(Operand::Value(key));
    let f = Operand::Value(ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.super_prop_get,
            vec![Operand::Value(base), key_box, this_box],
        ),
        Type::Any,
        None,
    ));
    ctx.emit_throw_check_owned(None, f, Type::Any);
    let f_tok = ctx.push_throw_temp(f, Type::Any);
    let packed = crate::ssa_lower_any_method_call::pack_any_argv(ctx, user_args);
    let argc = Operand::ConstI64(user_args.len() as i64);
    let arr_id = crate::ssa_lower::intern_arr_layout(ctx.arr_layouts, Type::Any);
    let arr = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(ctx.intrinsics.arr_alloc_any, vec![argc]),
        Type::Arr(arr_id),
        None,
    );
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.arr_any_push,
            vec![
                Operand::Value(arr),
                Operand::Value(packed.argv),
                argc,
                Operand::ConstPtrNull,
            ],
        ),
    );
    packed.release(ctx);
    let list = ctx.box_to_any(Operand::Value(arr));
    let r = Operand::Value(ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(ctx.intrinsics.reflect_apply, vec![f, this_box, list]),
        Type::Any,
        None,
    ));
    ctx.pop_throw_temp(f_tok);
    ctx.emit_drop_value(f, Type::Any);
    ctx.emit_drop_value(list, Type::Any);
    ctx.emit_throw_check_owned(None, r, Type::Any);
    r
}
