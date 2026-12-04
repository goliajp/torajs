//! `Type::Any` receiver arms of the Member-assign ladder — split
//! out of `ssa_lower_assign_member.rs` (file-size line): the
//! concrete-value pack, the Any-payload unbox path, and the shared
//! tag-gated `__torajs_any_member_set` tail (literal-key shell +
//! the L3b #13 key-parameterized core the dynamic-string-key index
//! write reuses). Semantics documented on each fn — behavior is
//! byte-for-byte the pre-split ladder.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

mod admitted;
mod member_set;
pub(crate) use admitted::{emit_admitted_set, lower_crossed_assign, private_slot_of_type};
pub(crate) use member_set::{emit_any_member_set, emit_any_member_set_dyn, write_back_recv};

pub(crate) fn lower_dynobj_assign(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj_val: Operand,
    field: &str,
    value: ExprId,
    obj_ident: &Option<String>,
    recv_owned: bool,
) -> Operand {
    let v_raw = ctx.lower_expr(value);
    lower_dynobj_assign_value(
        ctx,
        eid,
        obj_val,
        field,
        (value, v_raw),
        obj_ident,
        recv_owned,
    )
}

/// [`lower_dynobj_assign`] with the rhs `value` already lowered to
/// `v_raw`: a typed struct store whose number slot cannot hold the
/// value it was handed (an `any`, a `null`) joins the any lane here,
/// where the runtime fits the payload into the slot or keeps it in the
/// field's sidecar.
pub(crate) fn lower_dynobj_assign_value(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj_val: Operand,
    field: &str,
    (value, v_raw): (ExprId, Operand),
    obj_ident: &Option<String>,
    recv_owned: bool,
) -> Operand {
    // Chunk 566 — SHARE: the dynobj bucket takes its own +1 (the
    // refcounted arm's rc_inc / the Any payload path's
    // any_payload_rc_inc); no consume, so a borrow-shape rhs keeps
    // the source binding's stake and an owned temp releases its
    // surplus reference after the store.
    let transfers = ctx.expr_transfers_ownership(value);
    let v_ty = ctx.operand_ty(&v_raw);
    let v_keep = v_raw;
    // `o.u = undefined` — the rhs reaches here as ConstPtrNull, which
    // is also what null lowers to; only the checker's type separates
    // them. The stored tag already does (5 vs 0); the expression's
    // VALUE needs the same split, or `b = (o.u = undefined)` answers
    // null.
    let mut undef_rhs = false;
    let (tag_op, val_op): (Operand, Operand) = match v_ty {
        Type::I64 | Type::I32 => (Operand::ConstI64(2), v_raw),
        Type::F64 => {
            let cur_block = ctx.cur_block;
            let bits =
                ctx.f
                    .append_inst(cur_block, InstKind::BitCastF64ToI64(v_raw), Type::I64, None);
            (Operand::ConstI64(3), Operand::Value(bits))
        }
        Type::Bool => {
            let cur_block = ctx.cur_block;
            let zext =
                ctx.f
                    .append_inst(cur_block, InstKind::ZExtBoolToI64(v_raw), Type::I64, None);
            (Operand::ConstI64(1), Operand::Value(zext))
        }
        // Rotation 185 — a Str / Substr slot may hold a nullish repr
        // (NULL = JS null, the undefined sentinel cell / view); the
        // static tag-4 pack encoded the sentinel as a heap cell, so
        // `o.a = m[1]` (missed capture) read back as the string
        // "undefined". Same pair decode as box_to_tag_value; the
        // value half takes the bucket's +1 for a heap cell (chunk
        // 566 SHARE contract — rc/drop no-op on the sentinels).
        Type::Str => {
            let cur_block = ctx.cur_block;
            let tag_v = ctx.f.append_inst(
                cur_block,
                InstKind::call(ctx.intrinsics.anyv_str_slot_tag, vec![v_raw]),
                Type::I64,
                None,
            );
            let val_v = ctx.f.append_inst(
                cur_block,
                InstKind::call(ctx.intrinsics.anyv_str_slot_value, vec![v_raw]),
                Type::I64,
                None,
            );
            (Operand::Value(tag_v), Operand::Value(val_v))
        }
        Type::Substr => {
            let cur_block = ctx.cur_block;
            let tag_v = ctx.f.append_inst(
                cur_block,
                InstKind::call(ctx.intrinsics.anyv_substr_slot_tag, vec![v_raw]),
                Type::I64,
                None,
            );
            let val_v = ctx.f.append_inst(
                cur_block,
                InstKind::call(ctx.intrinsics.anyv_substr_slot_value, vec![v_raw]),
                Type::I64,
                None,
            );
            (Operand::Value(tag_v), Operand::Value(val_v))
        }
        // P4.0 — Type::Any must be unboxed BEFORE the is_refcounted
        // catch-all (see matching arm-order fix in
        // lower_dynobj_init). Step 7c: shim Call instead of inline
        // +8/+16 direct-offset Load (layout-decoupling).
        Type::Any => {
            let r =
                lower_dynobj_assign_any_payload(ctx, obj_val, field, v_raw, obj_ident, recv_owned);
            // §13.15.2 — the expression's value is the rhs. An owned
            // temp's stake TRANSFERS to the consumer (the release
            // this arm used to do here is now the consumer's); a
            // borrow takes a fresh box-aware share. See
            // `finish_assign_value` for why mint-then-release is not
            // an equivalent spelling.
            if !transfers {
                ctx.emit_owned_result_inc(r, Type::Any);
            }
            ctx.owned_member_reads.insert(eid);
            return r;
        }
        _ if v_ty.is_refcounted() => {
            // A typed array's NaN-box is only readable through its
            // elem-kind chain, and this lane never stamped one:
            // `o.x = [7, 8]` stored a block every any-side reader
            // answered empty for (`String(o.x)` printed nothing,
            // `o.x[0]` undefined) while an `any`-typed rhs — boxed
            // upstream, stamped upstream — read back fine. The same
            // omission the struct-field lane fixed in chunk 621;
            // no-op for non-Arr values.
            ctx.emit_arr_mark_kind(&v_raw);
            ctx.emit_rc_inc(v_raw);
            // a function slot's undefined cell stores as undefined
            if crate::ssa_lower_nullable_guard::holds_undef_cell(ctx, value, v_ty) {
                ctx.heap_slot_tag_value(v_raw)
            } else {
                (Operand::ConstI64(4), v_raw)
            }
        }
        Type::FnSig(_) => {
            crate::ssa_lower_call_fn_cell::fn_value_slot_pair(ctx, value, v_raw, true)
        }
        // 2026-07-16 — an `undefined` literal RHS (`obj.k = undefined`)
        // reaches here as ConstPtrNull; the checker still tagged
        // `expr_types[&value]` as `Type::Undefined`. Pre-fix both
        // undefined and null collapsed to tag 0 (null), so
        // `obj.length = undefined` read back as `null` (test262
        // `Array/prototype/join/S15.4.4.5_A2_T1.js` #4). Mirror
        // `lower_to_tag_value_raw`'s expr-aware undef gate.
        Type::Ptr if matches!(v_raw, Operand::ConstPtrNull) => {
            if matches!(
                ctx.expr_types.get(&value),
                Some(crate::check::Type::Undefined)
            ) {
                undef_rhs = true;
                (Operand::ConstI64(5), Operand::ConstI64(0))
            } else {
                (Operand::ConstI64(0), Operand::ConstI64(0))
            }
        }
        _ => panic!("ssa-lower: dynobj assign unsupported value type {v_ty:?}"),
    };
    let heap = v_ty.is_refcounted() && !matches!(v_ty, Type::Str | Type::Substr);
    if heap && private_slot_of_type(ctx, field, v_ty) {
        let entry = ctx
            .fn_table
            .kernel(crate::ssa_lower_intrinsics_any_cast::PRIV_ADMITTED_SET)
            .expect("declared with its kernel");
        let key = ctx.intern_string_literal(field);
        // a class body is strict code: a refusal throws
        emit_any_member_set_dyn(
            ctx, entry, obj_val, key, 1, tag_op, val_op, obj_ident, recv_owned,
        );
    } else {
        emit_any_member_set(ctx, obj_val, field, tag_op, val_op, obj_ident, recv_owned);
    }
    // §13.15.2 — the expression's value is the rhs: transfer an owned
    // temp's stake, share a borrow (see `finish_assign_value`). A
    // ConstPtrNull rhs (null / undefined) is not refcounted and
    // passes through untouched — except that undefined's identity
    // lives in the TAG, so its value is re-boxed rather than handed
    // back as the null-looking pointer.
    if undef_rhs {
        let cur_block = ctx.cur_block;
        let u = ctx.f.append_inst(
            cur_block,
            InstKind::BoxAny(5, Operand::ConstI64(0)),
            Type::Any,
            None,
        );
        return Operand::Value(u);
    }
    if v_ty.is_refcounted() {
        if !transfers {
            ctx.emit_owned_result_inc(v_keep, v_ty);
        }
        ctx.owned_member_reads.insert(eid);
    }
    v_keep
}

fn lower_dynobj_assign_any_payload(
    ctx: &mut LowerCtx<'_>,
    obj_val: Operand,
    field: &str,
    v_raw: Operand,
    obj_ident: &Option<String>,
    recv_owned: bool,
) -> Operand {
    let cur_block = ctx.cur_block;
    let tag_v = ctx.f.append_inst(
        cur_block,
        InstKind::call(ctx.intrinsics.any_unbox_tag, vec![v_raw]),
        Type::I64,
        None,
    );
    // Chunk 610 — owned unbox fuses unbox_value + payload_rc_inc
    // (ShortStr materialize was double-counted by the separate inc
    // and leaked).
    let cur_block = ctx.cur_block;
    let val_v = ctx.f.append_inst(
        cur_block,
        InstKind::call(ctx.intrinsics.any_unbox_value_owned, vec![v_raw]),
        Type::I64,
        None,
    );
    emit_any_member_set(
        ctx,
        obj_val,
        field,
        Operand::Value(tag_v),
        Operand::Value(val_v),
        obj_ident,
        recv_owned,
    );
    v_raw
}
