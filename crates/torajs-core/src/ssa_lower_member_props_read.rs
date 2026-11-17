//! T-27.b + T-29 — FnSig-as-Object + Array-as-Object Member read via
//! side-table-keyed-by-ptr props storage pulled out of
//! [`crate::ssa_lower::lower_expr_inner`]'s `Expr::Member` god-arm
//! as chunk-65 of the decomp (chunks 1-64 = ... + typed-receiver
//! Member props cluster).
//!
//! - **T-27.b** — `Type::FnSig(_)` receiver: intern the Member name as
//!   a `Str` literal, call `fnprops_get_own(fn, key, slot)` (the tag
//!   back, the value in an entry slot), load the slot and wrap the pair
//!   with `__torajs_any_box`. A function with no bag, or a missing key,
//!   answers `ANY_UNDEF` inside the runtime.
//! - **T-29** — `Type::Arr(_)` receiver: one `arr_member_value` call
//!   that falls through to the Array.prototype face on an own miss.
//!
//! Both arms must run AFTER the typed-receiver cluster
//! ([`crate::ssa_lower_member_typed_props`]) so Arr `.length` /
//! FnSig `.length` / `.name` short-circuits fire first; otherwise
//! the props side table would shadow those compile-time folds.
//!
//! Returns `Some(op)` on hit; `None` on miss (receiver type not
//! `FnSig` or `Arr`).

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj: ExprId,
    obj_val: Operand,
    obj_ty: Type,
    name: &str,
) -> Option<Operand> {
    match obj_ty {
        Type::FnSig(_) => Some(lower_fnprops_read(ctx, obj_val, name)),
        Type::Arr(_) => {
            // A nullable-arr receiver (un-narrowed exec/match miss)
            // reaches the props intrinsics as NULL — guard arms a
            // catchable TypeError first (`m.groups` on a miss; RC-4
            // F1a shape, same as the `.length` short-circuit).
            crate::ssa_lower_nullable_guard::emit_nullable_arr_guard(ctx, obj, &obj_val);
            // RFC 20260721 G5c — the own-expando probe alone answered
            // undefined for every builtin method NAME (`xs.toString`
            // read as a value); §10.1.8.1 OrdinaryGet continues to the
            // prototype, so the read rides a kernel that falls through
            // to the Array.prototype face on the own miss. Owned on
            // every arm — record the eid so consumers release it.
            let key_str = ctx.intern_string_literal(name);
            let cur_block = ctx.cur_block;
            let v = ctx.f.append_inst(
                cur_block,
                InstKind::Call(
                    ctx.intrinsics.arr_member_value,
                    vec![obj_val, Operand::Value(key_str)],
                ),
                Type::Any,
                None,
            );
            ctx.owned_member_reads.insert(eid);
            Some(Operand::Value(v))
        }
        _ => None,
    }
}

/// `f.<name>` off a function's props bag: one call answers the tag and
/// leaves the value in this function's own entry slot, loaded right
/// after the call (the runtime writes the slot on every path, a miss
/// included).
fn lower_fnprops_read(ctx: &mut LowerCtx<'_>, obj_val: Operand, name: &str) -> Operand {
    let key_str = ctx.intern_string_literal(name);
    let slot = match ctx.temps.fnprops_slot {
        Some(slot) => slot,
        None => {
            let slot = ctx.alloca_in_entry(Type::I64, Some("__fnprops_value"));
            ctx.temps.fnprops_slot = Some(slot);
            slot
        }
    };
    let cur_block = ctx.cur_block;
    let tag = ctx.f.append_inst(
        cur_block,
        InstKind::Call(
            ctx.intrinsics.fnprops_get_own,
            vec![obj_val, Operand::Value(key_str), Operand::Value(slot)],
        ),
        Type::I64,
        None,
    );
    let cur_block = ctx.cur_block;
    let value = ctx.f.append_inst(
        cur_block,
        InstKind::Load(Type::I64, Operand::Value(slot), 0),
        Type::I64,
        None,
    );
    let cur_block = ctx.cur_block;
    let box_v = ctx.f.append_inst(
        cur_block,
        InstKind::Call(
            ctx.intrinsics.any_box,
            vec![Operand::Value(tag), Operand::Value(value)],
        ),
        Type::Any,
        None,
    );
    Operand::Value(box_v)
}
