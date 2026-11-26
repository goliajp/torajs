//! The appends of a fill loop that reserved in front: a store at the
//! running length, the count kept in a slot, and the length word
//! settled from it.

use crate::ssa::{BinOp as SsaBinOp, InstKind, Operand, Type, ValueId};
use crate::ssa_lower::{ARR_LEN_OFF, LowerCtx, PreReserveState};

impl LowerCtx<'_> {
    /// Append `val` at the running length: store the slot, bump the
    /// count. Answers the NEW length, which is what JS `push` answers.
    ///
    /// `val` crosses as its own type. This is a direct slot store, not a
    /// `__torajs_arr_*` argument, so `raw_slot_arg`'s f64 → i64 bit
    /// crossing is neither needed nor wanted here.
    pub(crate) fn emit_prereserved_push(&mut self, st: PreReserveState, val: Operand) -> ValueId {
        // an element held in place is built by `inline_push`
        assert!(
            !matches!(self.f.value_type(st.arr_ptr), Type::Arr(a)
                if matches!(self.arr_layouts[a.0 as usize], Type::Inline(_))),
            "ssa-lower: a word stored into an inline array"
        );
        let slot0 = match st.slot0 {
            Some(s) => s,
            None => self.emit_slot0_now(st.arr_ptr),
        };
        let len_now = self.emit_prereserved_len(st);
        let len_x8 = self.f.append_inst(
            self.cur_block,
            InstKind::BinOp(SsaBinOp::Mul, Operand::Value(len_now), Operand::ConstI64(8)),
            Type::I64,
            None,
        );
        self.f.append_void(
            self.cur_block,
            InstKind::StoreDyn(val, Operand::Value(slot0), Operand::Value(len_x8)),
        );
        self.emit_prereserved_bump(st, len_now)
    }

    /// slot[0]'s address as the array's header says now: the data
    /// buffer plus `head * 8`.
    fn emit_slot0_now(&mut self, arr: ValueId) -> ValueId {
        let head_off = self.emit_arr_head_x8(Operand::Value(arr));
        let data_ptr = self.emit_arr_data_ptr(Operand::Value(arr));
        self.f.append_inst(
            self.cur_block,
            InstKind::BinOp(SsaBinOp::Add, data_ptr, head_off),
            Type::Ptr,
            None,
        )
    }

    /// The running length a pre-reserved append stores at.
    pub(crate) fn emit_prereserved_len(&mut self, st: PreReserveState) -> ValueId {
        self.f.append_inst(
            self.cur_block,
            InstKind::Load(Type::I64, Operand::Value(st.len_slot), 0),
            Type::I64,
            None,
        )
    }

    /// Count the element just stored at `len_now`: answers the new
    /// length, which is what JS `push` answers.
    pub(crate) fn emit_prereserved_bump(
        &mut self,
        st: PreReserveState,
        len_now: ValueId,
    ) -> ValueId {
        let len_next = self.f.append_inst(
            self.cur_block,
            InstKind::BinOp(SsaBinOp::Add, Operand::Value(len_now), Operand::ConstI64(1)),
            Type::I64,
            None,
        );
        self.f.append_void(
            self.cur_block,
            InstKind::Store(Operand::Value(len_next), Operand::Value(st.len_slot), 0),
        );
        // ...and into the cell, unless the lane proved nothing can
        // read it before the loop ends. The running count above is
        // what the next append reads; this store is what everyone
        // else reads, and nothing waits on it.
        if !st.defer_len {
            self.f.append_void(
                self.cur_block,
                InstKind::Store(
                    Operand::Value(len_next),
                    Operand::Value(st.arr_ptr),
                    ARR_LEN_OFF,
                ),
            );
        }
        len_next
    }

    /// Settle the cell's length word from the running count. Emitted
    /// at the loop's normal exit, and only where `defer_len` held the
    /// word back — otherwise every append already wrote it.
    pub(crate) fn emit_prereserved_len_writeback(&mut self, st: PreReserveState) {
        if !st.defer_len {
            return;
        }
        let final_len = self.f.append_inst(
            self.cur_block,
            InstKind::Load(Type::I64, Operand::Value(st.len_slot), 0),
            Type::I64,
            None,
        );
        self.f.append_void(
            self.cur_block,
            InstKind::Store(
                Operand::Value(final_len),
                Operand::Value(st.arr_ptr),
                ARR_LEN_OFF,
            ),
        );
    }
}
