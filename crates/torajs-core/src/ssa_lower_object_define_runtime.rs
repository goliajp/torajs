//! The runtime-descriptor arm of `Object.defineProperty` — split out
//! of [`crate::ssa_lower_object_define`], which sat at 502 lines as
//! registered debt, when the struct receiver gained a define surface.
//!
//! The descriptor here is a value, not a literal, so its fields are
//! read at runtime by a kernel; what this fn decides is which kernel,
//! which is a question about the RECEIVER's storage.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_object_define::{DefineKey, emit_key_release, is_typed_object, lower_key};

pub(crate) fn emit_define_runtime_desc(
    ctx: &mut LowerCtx,
    obj_op: Operand,
    obj_ty: Type,
    key: &DefineKey,
    receiver_ident: &Option<String>,
    desc_eid: ExprId,
) -> bool {
    let (key_op, key_owned) = lower_key(ctx, key);
    // Rotation 549 — the coerced key and an owned-temp descriptor
    // both stay alive across the may-throw points below (desc gate,
    // define kernel); park them so each throw path drops them. Pops
    // pair with every exit, LIFO with the receiver parked by
    // `emit_define_one`.
    let key_tok = if key_owned {
        Some(ctx.push_throw_temp(key_op, Type::Str))
    } else {
        None
    };
    let desc_op = ctx.lower_expr(desc_eid);
    let desc_ty = ctx.operand_ty(&desc_op);
    let desc_tok = ctx
        .throw_temp_of(desc_eid, &desc_op)
        .map(|(op, ty)| ctx.push_throw_temp(op, ty));
    let pop_parked = |ctx: &mut LowerCtx| {
        if let Some(t) = desc_tok {
            ctx.pop_throw_temp(t);
        }
        if let Some(t) = key_tok {
            ctx.pop_throw_temp(t);
        }
    };
    let desc_ptr: Operand = match desc_ty {
        // §6.2.6.5 step 1 gate BEFORE the unbox — an imm AnyValue's
        // payload is not a cell (the old path handed a number's bits
        // to define_from_desc as a pointer), and null / undefined /
        // primitive cells must throw (RFC 20260713 chunk B).
        Type::Any => {
            ctx.f.append_void(
                ctx.cur_block,
                InstKind::call(
                    ctx.intrinsics.throw_typeerror_if_not_desc_object,
                    vec![desc_op],
                ),
            );
            ctx.check_kernel();
            Operand::Value(ctx.any_unbox_value_as_ptr(desc_op))
        }
        // Heap cells whose shape the define_from_desc entry resolves
        // (Closure / Arr expando props dynobj at +24; a typed struct
        // reads through the kernel's `DescStore::Struct` layout walk
        // — RFC 20260721 刀 2 closed the old declined divergence).
        Type::Closure(_) | Type::Arr(_) | Type::Obj(_) => desc_op,
        _ if is_typed_object(desc_ty) => {
            pop_parked(ctx);
            return false;
        }
        // Statically-known primitive descriptor (`defineProperty(o,
        // "k", 5)` / `null` literal) — box once and let the helper
        // throw the §6.2.6.5 step 1 TypeError (same shape as
        // `emit_receiver_typecheck`'s primitive arm: the post-check
        // block is unreachable at runtime). Decided before the
        // obj-storage gate below: the throw needs no receiver storage,
        // so `defineProperty({}, "k", 5)` / an unfolded `{a: null}`
        // field throws instead of falling through.
        _ => {
            let boxed = ctx.box_to_any_from_expr(desc_eid, desc_op);
            ctx.f.append_void(
                ctx.cur_block,
                InstKind::call(
                    ctx.intrinsics.throw_typeerror_if_not_desc_object,
                    vec![boxed],
                ),
            );
            ctx.check_kernel();
            pop_parked(ctx);
            return true;
        }
    };
    let Some(obj_ptr) = define_receiver_cell(ctx, obj_op, &obj_ty) else {
        pop_parked(ctx);
        return true;
    };
    let slot = ctx.alloca(Type::Ptr, Some("__dynobj_slot"));
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(obj_ptr, Operand::Value(slot), 0),
    );
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::call(
            ctx.intrinsics.dynobj_define_from_desc,
            vec![Operand::Value(slot), key_op, desc_ptr],
        ),
    );
    // The helper borrows the descriptor; a fresh owned temp (call /
    // new product) still holds its own stake — release it here,
    // mirroring defineProperties' props release and the objlit
    // runtime arm's descriptor drop (pre-fix `defineProperty(o, k,
    // mkDesc())` leaked the descriptor cell per call). Unpark first:
    // the releases below run on the normal path unconditionally, so
    // the kernel throw-check after them must not drop them again.
    pop_parked(ctx);
    ctx.release_owned_temp(desc_eid, &desc_op);
    // 刀 18 — coerced key was owned Str; drop after helper borrowed it.
    emit_key_release(ctx, key_op, key_owned);
    ctx.check_kernel();
    if matches!(obj_ty, Type::Any) {
        ctx.emit_any_dynobj_writeback(receiver_ident, slot);
    }
    true
}

/// the pointer a define kernel takes for a receiver of static type `obj_ty`; `None` for a type that is no
/// object, where the receiver gate has already thrown
pub(crate) fn define_receiver_cell(
    ctx: &mut LowerCtx,
    obj_op: Operand,
    obj_ty: &Type,
) -> Option<Operand> {
    match obj_ty {
        Type::Any => Some(Operand::Value(ctx.any_unbox_value_as_ptr(obj_op))),
        Type::Arr(_) => {
            // kernel element writes are kind-aware, so mark at the reflection boundary
            ctx.emit_arr_mark_kind(&obj_op);
            Some(obj_op)
        }
        // the operand is the cell ptr; the kernel's receiver dispatch targets whichever +24
        // expando dict the tag names, and none of these cells relocates
        Type::Closure(_) | Type::FnSig(_) | Type::Obj(_) => Some(obj_op),
        t if crate::ssa_lower_index::shape_has_expando_bag(t) => Some(obj_op),
        _ => None,
    }
}
