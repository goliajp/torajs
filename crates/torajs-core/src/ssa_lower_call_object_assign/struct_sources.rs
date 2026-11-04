//! Typed sources onto a struct target, property by property.

use crate::ast::ExprId;
use crate::ssa::{BlockId, IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_struct_own_props::{
    PropSink, emit_prop_store, emit_prop_store_any, emit_prop_value, own_prop_sinks, own_props,
};

/// Each source of `Object.assign(args..)` onto its struct target,
/// property by property: a source getter answers its value, a target
/// setter receives it.
pub(super) fn assign_struct_sources(
    ctx: &mut LowerCtx<'_>,
    args: &[ExprId],
    (target_op, t_sid): (Operand, crate::ssa::StructId),
) {
    let t_layout = ctx.struct_layouts[t_sid.0 as usize].clone();
    let sinks = own_prop_sinks(&t_layout);
    // a cell of a class type that may hold another class's instance is
    // written by name, in its own layout
    let by_name = ctx.crossed_recv(args[0], None);
    for src_eid in &args[1..] {
        let source_op = ctx.lower_expr(*src_eid);
        let src_ty = ctx.operand_ty(&source_op);
        if src_ty == Type::Any {
            super::any_source_onto_struct(ctx, *src_eid, source_op, target_op);
            continue;
        }
        let Type::Obj(s_sid) = src_ty else {
            panic!("ssa-lower: Object.assign source must be a struct, got {src_ty:?}");
        };
        let s_layout = ctx.struct_layouts[s_sid.0 as usize].clone();
        // §20.1.2.1 step 4.c copies the source's ENUMERABLE own keys,
        // and a `defineProperty` on the source moves that set at run
        // time — which the compile-time member list cannot carry. The
        // header test costs one not-taken branch per source; only past
        // it is each member asked whether it is hidden right now.
        let exotic = crate::ssa_lower_struct_exotic_gate::emit_exotic_field_test(ctx, &source_op);
        for prop in own_props(&s_layout, ctx.fn_sigs) {
            // The checker matched the two property sets key-for-key, so
            // a missing sink here is a compiler bug, not a user error.
            let sink = sinks
                .iter()
                .find(|s| s.key == prop.key)
                .unwrap_or_else(|| {
                    panic!(
                        "ssa-lower: Object.assign source property `{}` has no target sink",
                        prop.key.lossy()
                    )
                })
                .sink;
            let next_blk = enter_unless_hidden(ctx, exotic, source_op, &prop.key);
            let (value, val_ty, owned) = emit_prop_value(ctx, &source_op, Some(*src_eid), &prop);
            match sink {
                _ if by_name => store_named(ctx, target_op, &prop.key, (value, val_ty), owned),
                PropSink::Data { ty, .. } if val_ty == Type::Any && ty != Type::Any => {
                    emit_prop_store_any(ctx, &target_op, &prop.key, value, owned)
                }
                _ => emit_prop_store(ctx, &target_op, &sink, value, owned, val_ty),
            }
            let end = ctx.cur_block;
            ctx.f.set_term(end, Terminator::Br(next_blk));
            ctx.cur_block = next_blk;
        }
        // every member was copied with its own +1, so a fresh source
        // (`Object.assign(t, { a: 1 })`) is released here
        ctx.release_owned_temp(*src_eid, &source_op);
    }
}

/// Branch to a fresh block that copies the member `key` of `source`
/// unless the member is non-enumerable now, which is asked only when
/// `exotic` (some member of the source was redefined); the copy block
/// is left current, and the block past the copy is answered.
fn enter_unless_hidden(
    ctx: &mut LowerCtx<'_>,
    exotic: Operand,
    source: Operand,
    key: &crate::ast::PropKey,
) -> BlockId {
    let copy_blk = ctx.f.add_block();
    let next_blk = ctx.f.add_block();
    let probe_blk = ctx.f.add_block();
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: exotic,
            then_blk: probe_blk,
            else_blk: copy_blk,
        },
    );
    // Redefined somewhere on this source — is it THIS member?
    ctx.cur_block = probe_blk;
    let key = ctx.intern_string_literal(key);
    let hidden = ctx.f.append_inst(
        probe_blk,
        InstKind::Call(
            ctx.intrinsics.obj_key_is_nonenumerable,
            vec![source, Operand::Value(key)],
        ),
        Type::I64,
        None,
    );
    let keep = ctx.f.append_inst(
        probe_blk,
        InstKind::ICmp(IPred::Eq, Operand::Value(hidden), Operand::ConstI64(0)),
        Type::Bool,
        None,
    );
    ctx.f.set_term(
        probe_blk,
        Terminator::CondBr {
            cond: Operand::Value(keep),
            then_blk: copy_blk,
            else_blk: next_blk,
        },
    );
    ctx.cur_block = copy_blk;
    next_blk
}

/// `value` (of type `ty`, `owned` or borrowed) written under `key` by
/// the [[Set]] of the target `obj`, a cell that may lay the key out
/// elsewhere than its type. A heap value the checker matched against
/// the target's property goes into the instance's own slot
/// (`__torajs_any_member_set_admitted`), where its typed readers look.
fn store_named(
    ctx: &mut LowerCtx<'_>,
    obj: Operand,
    key: &crate::ast::PropKey,
    (value, ty): (Operand, Type),
    owned: bool,
) {
    let boxed = ctx.box_to_any(obj);
    if !ty.is_refcounted() || matches!(ty, Type::Str | Type::Substr | Type::Any) {
        let (tag, val) = ctx.box_to_tag_value(value);
        let set = crate::ssa_lower_assign_member_any::emit_any_member_set;
        set(ctx, boxed, key.as_wtf8(), tag, val, &None, false);
        if owned {
            ctx.emit_drop_value(value, ty);
        }
        return;
    }
    // the slot takes its own +1, as the plain lane's heap arm does
    ctx.emit_arr_mark_kind(&value);
    if !owned {
        ctx.emit_rc_inc(value);
    }
    let key = ctx.intern_string_literal(key.as_wtf8());
    let tag = Operand::ConstI64(torajs_rc::AnySlotTag::Heap as i64);
    crate::ssa_lower_assign_member_any::emit_admitted_set(ctx, boxed, key, tag, value);
}
