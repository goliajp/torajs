//! `xs[i]++` / `++xs[i]`: the step of an array element. Moved out of
//! [`super`].

use super::Step;
use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_post_incr_len::incr_op_one;

pub(super) fn lower_index(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj: ExprId,
    index: ExprId,
    step: Step,
) -> Operand {
    let is_non_deque = ctx.arr_expr_is_non_deque(obj);
    let arr_val = ctx.lower_expr(obj);
    let arr_ty = ctx.operand_ty(&arr_val);
    // Cluster #4 blade 2 — an `any` (or boxed-struct) receiver's
    // keyed update rides the keyed kernels, mirroring
    // [`lower_member_any`]. A null/undefined receiver raises inside
    // the keyed read.
    if matches!(arr_ty, Type::Any | Type::Obj(_)) {
        let recv = if matches!(arr_ty, Type::Obj(_)) {
            ctx.box_to_any(arr_val)
        } else {
            arr_val
        };
        return crate::ssa_lower_post_incr_keyed::lower_index_any_keyed(
            ctx, eid, index, recv, step,
        );
    }
    let elem_ty = match arr_ty {
        Type::Arr(arr_id) => ctx.arr_layouts[arr_id.0 as usize],
        // A PRIMITIVE receiver: `n[0]++` is §13.4.4.1 over a value
        // with no properties, so it raises the TypeError §10.1.8.1
        // owes a strict-mode write — which is exactly what the keyed
        // any lane above already answers. Only the typed spelling was
        // refused, and only by the panic below: a specialized body's
        // `n[0]++` said "not yet supported: post-incr index on
        // non-array I64" while `const n: any = 1; n[0]++` threw.
        //
        // The other shapes this arm catches (Map, Set, Date, RegExp …)
        // deliberately keep the loud refusal. Asked one at a time
        // rather than assumed from the member ladder's list: the keyed
        // any lane does NOT increment a Map's expando —
        // `mm[0] = 5; mm[0]++` leaves it at 5 where bun answers 6 —
        // so boxing them here would trade a compile-time refusal for
        // a silent wrong answer, which is the trade rotation 608
        // declined on the read side. They are registered against that
        // lane instead.
        Type::I64 | Type::I32 | Type::F64 | Type::Bool | Type::Str | Type::Substr => {
            let boxed = ctx.box_to_any(arr_val);
            return crate::ssa_lower_post_incr_keyed::lower_index_any_keyed(
                ctx, eid, index, boxed, step,
            );
        }
        other => panic!("ssa-lower: post-incr index on non-array {other:?}"),
    };
    // An `any[]` element is a NaN-box: the raw add below would add to
    // its bits, and the unchecked slot store skips everything an
    // element write can mean (an index past the end, an accessor, an
    // arguments object's own index in its props bag). The keyed lane
    // does the §13.4 update through the element kernels.
    if elem_ty == Type::Any {
        let boxed = ctx.box_to_any(arr_val);
        return crate::ssa_lower_post_incr_keyed::lower_index_any_keyed(
            ctx, eid, index, boxed, step,
        );
    }
    if matches!(elem_ty, Type::I64 | Type::I32 | Type::F64) {
        return lower_number_elem(ctx, eid, (arr_val, is_non_deque), index, elem_ty, step);
    }
    let idx_val = ctx.lower_index_operand(index);
    let (offset_base, offset) = ctx.emit_arr_slot_byte_offset(arr_val, idx_val, 8, is_non_deque);
    let cur_block = ctx.cur_block;
    let old = ctx.f.append_inst(
        cur_block,
        InstKind::LoadDyn(elem_ty, offset_base, offset),
        elem_ty,
        None,
    );
    let (one, op) = incr_op_one(elem_ty, step.is_inc);
    let cur_block = ctx.cur_block;
    let new_v = ctx.f.append_inst(
        cur_block,
        InstKind::BinOp(op, Operand::Value(old), one),
        elem_ty,
        None,
    );
    ctx.f.append_void(
        cur_block,
        InstKind::StoreDyn(Operand::Value(new_v), offset_base, offset),
    );
    if step.is_prefix {
        Operand::Value(new_v)
    } else {
        Operand::Value(old)
    }
}

/// The step of a number element (§13.4.2.1 / §13.4.4.1): the read and
/// the write are the element read and the element store an assignment
/// takes, so an index past the end reads `undefined` (NaN after the
/// step) and grows the array, an index that is not an integer names a
/// property, and a non-writable index or a locked array refuses the
/// write the way `xs[i] = v` does. The postfix answer is ToNumeric of
/// the old value: the undefined sentinel a hole or an index past the
/// end reads answers a plain NaN, every other value (a -0 included) is
/// answered as read.
fn lower_number_elem(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    (arr_val, is_non_deque): (Operand, bool),
    index: ExprId,
    elem_ty: Type,
    step: Step,
) -> Operand {
    let (idx_val, nonint) = crate::ssa_lower_index_nonintegral::lower_typed_read_index(ctx, index);
    let old = crate::ssa_lower_index::lower_typed_index_checked(
        ctx,
        arr_val,
        idx_val,
        is_non_deque,
        elem_ty,
        false,
        nonint,
        false,
    );
    let (one, op) = incr_op_one(elem_ty, step.is_inc);
    let new_v = InstKind::BinOp(op, old, one);
    let new_v = Operand::Value(ctx.f.append_inst(ctx.cur_block, new_v, elem_ty, None));
    // the answer of a postfix step is ToNumber(old): a hole or an index
    // past the end reads the undefined sentinel, which must answer NaN,
    // and `old - 0` is folded to `old` before any arithmetic could quiet it
    let old = if elem_ty == Type::F64 && !step.is_prefix {
        ctx.canon_f64_away_from_sentinel(old)
    } else {
        old
    };
    let expando_arm = ctx.emit_nonintegral_store_split(nonint);
    let store = crate::ssa_lower_index_assign_guards::TypedStore {
        arr_val,
        idx_val,
        v: new_v,
        elem_ty,
        transfers: false,
        is_non_deque,
    };
    ctx.emit_typed_store_arms(store, None, true);
    if let Some((expando_blk, _join_unused, raw)) = expando_arm {
        ctx.emit_nonintegral_index_expando_store(expando_blk, raw, eid, &new_v, &arr_val);
    }
    if step.is_prefix { new_v } else { old }
}
