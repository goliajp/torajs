//! Per-store header-bit branches on the typed element-assign path —
//! the §10.4.2.1 integrity refusal (before the slot is written) and
//! the hole revive (after). Split out of `ssa_lower_index_assign.rs`
//! under the 500-line file rule when the integrity gate landed.
//!
//! Both read the SAME header word, and both are shaped so a plain
//! array pays one predictable not-taken branch: the flags that can
//! make an index special all live in the top u16 of the header, so
//! one mask decides whether the slow block runs at all.

use crate::ast::{Expr, ExprId};
use crate::ssa::{BlockId, IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_index_assign::WriteBack;

mod any_elem;

pub(crate) use any_elem::declare;

/// Header word is `[refcount u32 | tag u16 | flags u16]`, so a flags
/// bit N sits at bit 48+N of the I64 load.
const FLAGS_SHIFT: u32 = 48;

/// One typed element store: the receiver and index, the fitted value,
/// whether that value's stake transfers to the slot, and the slot
/// addressing.
pub(crate) struct TypedStore {
    pub(crate) arr_val: Operand,
    pub(crate) idx_val: Operand,
    pub(crate) v: Operand,
    pub(crate) elem_ty: Type,
    pub(crate) transfers: bool,
    pub(crate) is_non_deque: bool,
}

/// Where a sloppy store the integrity guard refuses goes instead: the
/// store's join, with the value whose slot stake it releases when
/// `release` (the stake is the assignment's own only when its value
/// is discarded or was minted for the slot).
pub(crate) struct Refused {
    pub(crate) join: BlockId,
    pub(crate) v: Operand,
    pub(crate) elem_ty: Type,
    pub(crate) release: bool,
}

impl<'a> LowerCtx<'a> {
    /// §10.4.2.1 — refuse a store into a non-writable index (an
    /// explicit `writable: false` shadow, or any index of a frozen
    /// array) before the slot is written. The `any`-receiver lane
    /// gates inside its kernel; the typed tier stores straight into
    /// the slot, so it needs the gate emitted.
    ///
    /// A plain array pays one predictable not-taken branch: the four
    /// header bits that can make an index non-writable
    /// (defineProperty shadow / frozen / sealed / non-extensible) test
    /// as ONE mask over the same header word the hole-revive branch
    /// below already loads, and only a hit calls the kernel.
    pub(crate) fn emit_index_integrity_guard(
        &mut self,
        arr_val: &Operand,
        idx_val: &Operand,
        refused: Refused,
    ) -> BlockId {
        let mask = ((torajs_abi::FLAG_ARR_EXOTIC_INDEX
            | torajs_abi::FLAG_FROZEN
            | torajs_abi::FLAG_SEALED
            | torajs_abi::FLAG_NON_EXTENSIBLE) as i64)
            << FLAGS_SHIFT;
        let hdr = self.f.append_inst(
            self.cur_block,
            InstKind::Load(Type::I64, *arr_val, 0),
            Type::I64,
            None,
        );
        let bits = self.f.append_inst(
            self.cur_block,
            InstKind::BinOp(
                crate::ssa::BinOp::And,
                Operand::Value(hdr),
                Operand::ConstI64(mask),
            ),
            Type::I64,
            None,
        );
        let guarded = self.f.append_inst(
            self.cur_block,
            InstKind::ICmp(IPred::Ne, Operand::Value(bits), Operand::ConstI64(0)),
            Type::Bool,
            None,
        );
        let check_blk = self.f.add_block();
        let cont_blk = self.f.add_block();
        let cur = self.cur_block;
        self.f.set_term(
            cur,
            Terminator::CondBr {
                cond: Operand::Value(guarded),
                then_blk: check_blk,
                else_blk: cont_blk,
            },
        );
        self.cur_block = check_blk;
        if self.sloppy_refusals() {
            self.emit_index_refusal_skip(arr_val, idx_val, refused);
        } else {
            self.f.append_void(
                check_blk,
                InstKind::call(
                    self.intrinsics.arr_index_check_store,
                    vec![*arr_val, *idx_val],
                ),
            );
            // The kernel ARMS the TypeError (the `obj_check_not_frozen`
            // shape); this diverts to the user's handler before the
            // slot is written.
            self.emit_throw_check(None);
        }
        // The guarded arm is left open for the caller: it stores on its
        // own and then asks the hole-revive question, which the clean
        // arm never has to.
        let guarded = self.cur_block;
        self.cur_block = cont_blk;
        guarded
    }

    /// The typed store's arms after its value is fitted: the bounds
    /// guard (out of range grows through the kernel), the slot's stake,
    /// the integrity guard, and the two in-range stores. `release` is
    /// [`Self::refusal_releases`]'s answer. Leaves `cur_block` on the
    /// join.
    pub(crate) fn emit_typed_store_arms(
        &mut self,
        s: TypedStore,
        moved_from: Option<String>,
        release: bool,
    ) {
        let TypedStore {
            arr_val,
            idx_val,
            v,
            elem_ty,
            transfers,
            is_non_deque,
        } = s;
        let move_in = moved_from.is_some();
        let join_blk = self.emit_index_bounds_guard(
            &arr_val,
            &idx_val,
            &v,
            elem_ty,
            transfers,
            (move_in, release),
        );
        // The slot's +1 lands inside the in-bounds write block — the
        // OOB path stores nothing and must not mint a stake.
        if !transfers && !elem_ty.is_copy() && !move_in {
            self.emit_rc_inc(v);
        }
        let refused = Refused {
            join: join_blk,
            v,
            elem_ty,
            release,
        };
        let guarded_blk =
            self.emit_integrity_guard_then_move(&arr_val, &idx_val, moved_from, refused);
        // A clean header (the common arm) has no hole shadow either —
        // the hole bit is one of the bits the guard just tested — so
        // the store goes straight to the join; only the guarded arm
        // asks the revive question after its store.
        self.emit_typed_slot_store(arr_val, idx_val, is_non_deque, elem_ty, v);
        let fast = self.cur_block;
        self.f.set_term(fast, Terminator::Br(join_blk));
        self.cur_block = guarded_blk;
        self.emit_typed_slot_store(arr_val, idx_val, is_non_deque, elem_ty, v);
        self.emit_hole_revive_branch(&arr_val, &idx_val, join_blk);
    }

    /// Whether this function's typed element stores take the sloppy
    /// refusal arms: sloppy code, in a program that spells a way to
    /// lock an index (in any other no store is ever refused).
    fn sloppy_refusals(&self) -> bool {
        crate::ssa_lower_set_flavor::cur_fn_is_sloppy(self)
            && self.ast.accessor_field_names.may_refuse_index_store()
    }

    /// Whether a refused store releases the stake its slot would have
    /// taken. A fresh value is the slot's to keep, and the assignment
    /// answers it borrowed from there; once sloppy code can refuse the
    /// store, an answer somebody reads (`r = (a[i] = {})`) needs a
    /// stake of its own, so it is minted here (an index that is not an
    /// integer has minted it already) and the refused arm releases the
    /// slot's.
    pub(crate) fn refusal_releases(
        &mut self,
        eid: ExprId,
        v: &Operand,
        transfers: bool,
        split: bool,
    ) -> bool {
        if !transfers || split || self.discarded_stmt_expr == Some(eid) {
            return true;
        }
        if !self.sloppy_refusals() {
            return false;
        }
        crate::ssa_lower_index_assign::mint_index_assign_value(self, eid, v);
        true
    }

    /// The typed store's out-of-range arm: grow-as-holes through the
    /// kernel of the function's goal. A non-extensible array refuses
    /// the new index; the strict kernel releases the value and raises,
    /// the soft one stores nothing and answers so, and `refused` names
    /// the stake this arm then releases (none when the assignment's
    /// value still holds it).
    pub(crate) fn emit_typed_grow_call(
        &mut self,
        args: Vec<Operand>,
        refused: Option<(Operand, Type)>,
    ) {
        if !self.sloppy_refusals() {
            let strict = self.intrinsics.arr_typed_set_grow;
            self.f
                .append_void(self.cur_block, InstKind::call(strict, args));
            self.emit_throw_check(None);
            return;
        }
        let soft = self
            .fn_table
            .kernel("__torajs_arr_typed_set_grow_soft")
            .expect("declared with its kernel");
        let r = self
            .f
            .append_inst(self.cur_block, InstKind::call(soft, args), Type::I64, None);
        self.emit_throw_check(None);
        let Some((v, ty)) = refused else {
            return;
        };
        let hit = self.cmp(IPred::Ne, Operand::Value(r), Operand::ConstI64(0));
        let drop_blk = self.f.add_block();
        let after = self.f.add_block();
        let cur = self.cur_block;
        self.f.set_term(
            cur,
            Terminator::CondBr {
                cond: hit,
                then_blk: drop_blk,
                else_blk: after,
            },
        );
        self.cur_block = drop_blk;
        self.emit_drop_value(v, ty);
        let db = self.cur_block;
        self.f.set_term(db, Terminator::Br(after));
        self.cur_block = after;
    }

    /// Sloppy code discards a refused [[Set]] (§13.15.2 PutValue): the
    /// store is skipped and the assignment still answers its value.
    /// Leaves `cur_block` on the store arm.
    fn emit_index_refusal_skip(&mut self, arr_val: &Operand, idx_val: &Operand, refused: Refused) {
        let leg = self
            .fn_table
            .kernel(any_elem::INDEX_REFUSES_STORE)
            .expect("declared with its kernel");
        let r = self.f.append_inst(
            self.cur_block,
            InstKind::call(leg, vec![*arr_val, *idx_val]),
            Type::I32,
            None,
        );
        let hit = self.cmp(IPred::Ne, Operand::Value(r), Operand::ConstI32(0));
        let skip_blk = self.f.add_block();
        let store_blk = self.f.add_block();
        let cur = self.cur_block;
        self.f.set_term(
            cur,
            Terminator::CondBr {
                cond: hit,
                then_blk: skip_blk,
                else_blk: store_blk,
            },
        );
        self.cur_block = skip_blk;
        // the stake the slot would have taken
        if refused.release && !refused.elem_ty.is_copy() {
            self.emit_drop_value(refused.v, refused.elem_ty);
        }
        let sb = self.cur_block;
        self.f.set_term(sb, Terminator::Br(refused.join));
        self.cur_block = store_blk;
    }

    /// The typed slot store itself: the head-aware byte offset, the
    /// old element's release for a counted element type, the write.
    pub(crate) fn emit_typed_slot_store(
        &mut self,
        arr_val: Operand,
        idx_val: Operand,
        is_non_deque: bool,
        elem_ty: Type,
        v: Operand,
    ) {
        let (offset_base, offset) =
            self.emit_arr_slot_byte_offset(arr_val, idx_val, 8, is_non_deque);
        if !elem_ty.is_copy() {
            let old = self.f.append_inst(
                self.cur_block,
                InstKind::LoadDyn(elem_ty, offset_base, offset),
                elem_ty,
                None,
            );
            self.emit_drop_value(Operand::Value(old), elem_ty);
        }
        self.f
            .append_void(self.cur_block, InstKind::StoreDyn(v, offset_base, offset));
    }

    pub(crate) fn emit_hole_revive_branch(
        &mut self,
        arr_val: &Operand,
        idx_val: &Operand,
        join_blk: BlockId,
    ) {
        let hdr = self.f.append_inst(
            self.cur_block,
            InstKind::Load(Type::I64, *arr_val, 0),
            Type::I64,
            None,
        );
        let exotic_bit = self.f.append_inst(
            self.cur_block,
            InstKind::BinOp(
                crate::ssa::BinOp::And,
                Operand::Value(hdr),
                Operand::ConstI64(i64::MIN),
            ),
            Type::I64,
            None,
        );
        let is_exotic = self.f.append_inst(
            self.cur_block,
            InstKind::ICmp(IPred::Ne, Operand::Value(exotic_bit), Operand::ConstI64(0)),
            Type::Bool,
            None,
        );
        let revive_blk = self.f.add_block();
        let wb = self.cur_block;
        self.f.set_term(
            wb,
            Terminator::CondBr {
                cond: Operand::Value(is_exotic),
                then_blk: revive_blk,
                else_blk: join_blk,
            },
        );
        self.cur_block = revive_blk;
        self.f.append_void(
            self.cur_block,
            InstKind::call(
                self.intrinsics.arr_index_revive_idx,
                vec![*arr_val, *idx_val],
            ),
        );
        let rb = self.cur_block;
        self.f.set_term(rb, Terminator::Br(join_blk));
        self.cur_block = join_blk;
    }

    /// Rotation 623 — the typed store's arm for an index that is not
    /// an integer: `xs[1.5] = v` names the property "1.5" (§7.1.19),
    /// and the keyed kernel makes that expando the way it does for an
    /// `any` receiver. Entered from `lower_index_assign`'s flag branch
    /// with the value already lowered (evaluation order) and the
    /// assignment's own stake already minted ahead of the split, so
    /// both arms answer the consumer alike; leaves `cur_block` where
    /// the typed arm's join left it.
    pub(crate) fn emit_nonintegral_index_expando_store(
        &mut self,
        expando_blk: BlockId,
        raw_key: Operand,
        value: ExprId,
        v_raw: &Operand,
        arr_val: &Operand,
    ) {
        let after = self.cur_block;
        self.cur_block = expando_blk;
        let v_ty = self.operand_ty(v_raw);
        let (tag_op, value_op) = self.pack_any_slot_value_shared(value, v_raw, v_ty);
        let boxed_arr = self.box_to_any(*arr_val);
        let boxed_key = self.box_to_any(raw_key);
        crate::ssa_lower_index_any_key::AnyNumericKey::Boxed(boxed_key).emit_set(
            self,
            boxed_arr,
            tag_op,
            value_op,
            Operand::ConstPtrNull,
        );
        self.emit_throw_check(None);
        let eb = self.cur_block;
        self.f.set_term(eb, Terminator::Br(after));
        self.cur_block = after;
    }

    /// The store's split on a "not an integer" index (`lower_typed
    /// _read_index`): opens the expando block and leaves `cur_block`
    /// on the element-store block; the caller stores, branches to
    /// the join, and hands the expando block to
    /// `emit_nonintegral_index_expando_store`.
    pub(crate) fn emit_nonintegral_store_split(
        &mut self,
        nonint: Option<(Operand, Operand)>,
    ) -> Option<(BlockId, BlockId, Operand)> {
        let (flag, raw) = nonint?;
        let expando_blk = self.f.add_block();
        let store_blk = self.f.add_block();
        let join_blk = self.f.add_block();
        let cb = self.cur_block;
        self.f.set_term(
            cb,
            Terminator::CondBr {
                cond: flag,
                then_blk: expando_blk,
                else_blk: store_blk,
            },
        );
        self.cur_block = store_blk;
        Some((expando_blk, join_blk, raw))
    }

    /// bug-327 C3 — the receiver's write-back slot (the two shapes
    /// arr_push supports): present, the growable helper; absent, the
    /// plain entry whose OOB path is a loud RangeError.
    pub(crate) fn resolve_index_writeback(&self, obj: ExprId) -> Option<WriteBack> {
        if let Expr::Ident(name) = self.ast.get_expr(obj) {
            if self.locals.contains_key(name) {
                Some(WriteBack::Local)
            } else if self.globals.contains_key(name) {
                Some(WriteBack::Global)
            } else {
                None
            }
        } else {
            None
        }
    }

    /// A store through an array receiver that may be holding the
    /// generic undefined cell (a declared field nothing has written
    /// yet, a read past the end of an array of arrays) raises the
    /// TypeError §7.1.18 ToObject raises in PutValue — after the rhs
    /// exists (§13.15.2), so an owned rhs is parked across the raise.
    /// The store itself would have written through the cell.
    pub(crate) fn emit_store_recv_guard(
        &mut self,
        obj: ExprId,
        recv: &Operand,
        value: ExprId,
        v: &Operand,
    ) {
        let recv_ty = self.operand_ty(recv);
        if !crate::ssa_lower_nullable_guard::holds_undef_cell(self, obj, recv_ty) {
            return;
        }
        let v_ty = self.operand_ty(v);
        let parked = (!v_ty.is_copy() && self.expr_transfers_ownership(value))
            .then(|| self.push_throw_temp(*v, v_ty));
        crate::ssa_lower_nullable_guard_emit::emit_undefable_heap_guard(self, obj, recv);
        if let Some(token) = parked {
            self.pop_throw_temp(token);
        }
    }
}
