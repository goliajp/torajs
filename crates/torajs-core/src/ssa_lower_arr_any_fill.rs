//! `Array<Any>.fill(v, start?, end?)` lowering — NaN-box-encode `v`
//! into a (tag, value) pair, emit `__torajs_arr_fill_any` over the
//! clamped range. Lifted out of `ssa_lower_str.rs` so the Any-elem
//! arm doesn't grow the str-method dispatcher's known-debt and so
//! the (tag, value) encoding shape stays close to the sibling
//! `emit_arr_any_push_at_value` helper.
//!
//! Pre-fix `arr.fill(v)` on Array<Any> typed-checked against
//! `v: Any` ([S127-4-style typecheck-only escape unblocks the
//! callable surface, but ssa-lower still wrote raw bits through
//! `__torajs_arr_fill` + the non-Copy per-slot loop with
//! `StoreDyn(value, off)` — `value` was a raw int, not a
//! NaN-boxed AnyValue], the slot decoded as garbage on the next
//! read and SIGSEGV'd in the heap-walker drop). The new runtime
//! helper `__torajs_arr_fill_any(arr, tag, value, start, end)`
//! does the box pack + per-slot drop + rc_inc on the runtime side
//! so the SSA emit stays a single Call.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::{ARR_LEN_OFF, LowerCtx};
use crate::ssa_lower_str_arr_fill::normalize_range_bound;

impl<'a> LowerCtx<'a> {
    /// `xs.fill(v)` / `xs.fill(v, start)` / `xs.fill(v, start, end)`
    /// for `Array<Any>`. `recv_op` is the receiver ptr; `args` carry
    /// `[value, start?, end?]`. Returns the same receiver — fill is
    /// in-place and never reallocs.
    pub(crate) fn emit_arr_any_fill_at(
        &mut self,
        recv_op: Operand,
        args: &[ExprId],
        recv_ty: Type,
    ) -> Operand {
        let v_raw = self.lower_expr(args[0]);
        // Chunk 565 — filling shares the value: no consume. The
        // runtime helper rc_inc's per replaced slot, so a borrow-
        // shape arg needs no caller-side action (the source binding
        // keeps its stake); an owned temp's own reference is
        // surplus and drops after the fill.
        let transfers = self.expr_transfers_ownership(args[0]);
        let v_ty = self.operand_ty(&v_raw);
        let v_keep = v_raw;
        let (tag_op, val_op): (Operand, Operand) = match v_ty {
            _ if self.stores_undef(args[0], v_ty) => (Operand::ConstI64(5), Operand::ConstI64(0)),
            Type::I64 | Type::I32 => (Operand::ConstI64(2), v_raw),
            Type::F64 => {
                let bits = self.f.append_inst(
                    self.cur_block,
                    InstKind::BitCastF64ToI64(v_raw),
                    Type::I64,
                    None,
                );
                (Operand::ConstI64(3), Operand::Value(bits))
            }
            Type::Bool => {
                let zext = self.f.append_inst(
                    self.cur_block,
                    InstKind::ZExtBoolToI64(v_raw),
                    Type::I64,
                    None,
                );
                (Operand::ConstI64(1), Operand::Value(zext))
            }
            // Type::Any must be handled BEFORE the is_refcounted
            // catch-all (Type::Any is itself refcounted; the
            // catch-all would stamp tag=4 over immediates).
            Type::Any => {
                let tag_v = self.f.append_inst(
                    self.cur_block,
                    InstKind::call(self.intrinsics.any_unbox_tag, vec![v_raw]),
                    Type::I64,
                    None,
                );
                let val_v = self.f.append_inst(
                    self.cur_block,
                    InstKind::call(self.intrinsics.any_unbox_value, vec![v_raw]),
                    Type::I64,
                    None,
                );
                (Operand::Value(tag_v), Operand::Value(val_v))
            }
            // a function slot's undefined cell fills as undefined
            _ if crate::ssa_lower_nullable_guard::holds_undef_cell(self, args[0], v_ty) => {
                self.heap_slot_tag_value(v_raw)
            }
            _ if v_ty.is_refcounted() => {
                // ANY_HEAP value — per-slot ownership comes from
                // the runtime helper's inc; the caller-side value
                // reference is untouched here (borrow stays with
                // the source binding; an owned temp drops below).
                (Operand::ConstI64(4), v_raw)
            }
            Type::FnSig(_) => {
                crate::ssa_lower_call_fn_cell::fn_value_slot_pair(self, args[0], v_raw, false)
            }
            Type::Ptr => {
                if matches!(v_raw, Operand::ConstPtrNull) {
                    (Operand::ConstI64(0), Operand::ConstI64(0))
                } else {
                    (Operand::ConstI64(4), v_raw)
                }
            }
            _ => panic!("ssa-lower: Array<Any>.fill unsupported value type {v_ty:?}"),
        };
        let len_for_norm = self.f.append_inst(
            self.cur_block,
            InstKind::Load(Type::I64, recv_op, ARR_LEN_OFF),
            Type::I64,
            None,
        );
        // §23.1.3.7 steps 4/6 read both bounds through
        // ToIntegerOrInfinity, which refuses no value. This lane fed
        // `lower_expr` straight into `relative_to_len`, whose doc says
        // it takes an already-numeric index -- so null, undefined, an
        // object with `valueOf` and a Symbol each reached
        // `coerce_to_i64`'s fallthrough and died there as a
        // compile-time refusal. The Copy lane has taken
        // `normalize_range_bound` since r678; the two lanes differ in
        // how an element is *stored*, never in how a bound is *read*,
        // so the bound belongs to the same road. It also carries the
        // two defaults this arm had to spell inline, plus the
        // undefined-tag select that an `any` box needs.
        let start = normalize_range_bound(self, args, 1, Operand::ConstI64(0), len_for_norm);
        let end = normalize_range_bound(self, args, 2, Operand::Value(len_for_norm), len_for_norm);
        // S310 — lower-and-drop trailing args past the 3 useful
        // (value, start, end) slots per ES §23.1.3.7 trailing-arg
        // ignore. check.rs S246/S310 widen + ssa_lower_str S298
        // skip(3) loop already handle the typed-tier path; mirror
        // the Any-elem path for parity.
        for &a in args.iter().skip(3) {
            let _ = self.lower_expr(a);
        }
        let settle_raw = if matches!(v_ty, Type::Any) {
            Some(val_op)
        } else {
            None
        };
        let v = self.f.append_inst(
            self.cur_block,
            InstKind::call(
                self.intrinsics.arr_fill_any,
                vec![recv_op, tag_op, val_op, start, end],
            ),
            recv_ty,
            None,
        );
        // the fill helper only borrowed the pair (per-slot inc on
        // the runtime side) — reclaim a ShortStr-materialized temp
        // (no-op otherwise).
        if let Some(raw) = settle_raw {
            self.f.append_void(
                self.cur_block,
                InstKind::call(self.intrinsics.any_unbox_settle, vec![v_keep, raw]),
            );
        }
        // An owned-temp fill value has served its purpose — the
        // slots hold their own refs from the runtime helper; the
        // temp's surplus reference releases here (chunk 565).
        if transfers && v_ty.is_refcounted() {
            self.emit_drop_value(v_keep, v_ty);
        }
        // RFC 20260705 owned-result invariant: chaining result
        // carries its own ref.
        self.emit_rc_inc(Operand::Value(v));
        Operand::Value(v)
    }
}
