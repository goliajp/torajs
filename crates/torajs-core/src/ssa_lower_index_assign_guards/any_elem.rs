//! The `Array<any>` element store's §10.4.2.1 refusal: the any-slot
//! kernel writes whatever it is handed, so the lowering asks the
//! element domain first, through the runtime's own per-index probes.

use crate::ssa::id_hash::HashMap;

use super::FLAGS_SHIFT;
use crate::ssa::{BlockId, FuncId, IPred, InstKind, Module, Operand, Terminator, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// §10.4.2.1 refusal of a store into one live index: not writable, or
/// a hole on a non-extensible cell (`(arr, idx) -> refused`).
pub(super) const INDEX_REFUSES_STORE: &str = "__torajs_arr_index_refuses_store";
/// The accessor pair behind an index, or null (`(arr, idx) -> pair`).
const INDEX_ACCESSOR: &str = "__torajs_arr_index_accessor";

pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    declare_intrinsic(
        module,
        fn_table,
        INDEX_REFUSES_STORE,
        &[Type::Ptr, Type::I64],
        Type::I32,
    );
    declare_intrinsic(
        module,
        fn_table,
        INDEX_ACCESSOR,
        &[Type::Ptr, Type::I64],
        Type::Ptr,
    );
}

/// The header bits that lock an index against a store, or the cell
/// against a new index.
const LOCK_BITS: u16 = torajs_abi::FLAG_FROZEN
    | torajs_abi::FLAG_SEALED
    | torajs_abi::FLAG_NON_EXTENSIBLE
    | torajs_abi::FLAG_ARR_LENGTH_RO;

/// The `(tag, value)` pair's tag for a counted heap cell.
const ANY_HEAP_TAG: i64 = torajs_abi::AnySlotTag::Heap as i64;

impl<'a> LowerCtx<'a> {
    /// §10.4.2.1 [[Set]] refusal before an `Array<any>` element store
    /// of the pair `(tag, value)`. The element kernel writes whatever
    /// it is handed, so a non-writable data index (a definer's shadow, a
    /// frozen array) and a new index on a locked array (non-extensible,
    /// or a non-writable `length`) are refused here: the pair is
    /// released, strict code raises the TypeError, and the store is
    /// skipped. An accessor index is left to the kernel, which runs its
    /// setter. A program that spells none of the ways to lock an index
    /// gets no guard; otherwise a plain array pays one predictable
    /// not-taken branch on the header word.
    ///
    /// Leaves `cur_block` on the store block. `Some(done)` when a guard
    /// was emitted: the caller ends its store block with a branch there
    /// and continues from it.
    pub(crate) fn emit_any_elem_refusal_guard(
        &mut self,
        arr_val: Operand,
        idx_val: Operand,
        pair: (Operand, Operand),
    ) -> Option<BlockId> {
        if !self.ast.accessor_field_names.may_refuse_index_store() {
            return None;
        }
        let hdr = self.f.append_inst(
            self.cur_block,
            InstKind::Load(Type::I64, arr_val, 0),
            Type::I64,
            None,
        );
        let exotic = (torajs_abi::FLAG_ARR_EXOTIC_INDEX | LOCK_BITS) as i64;
        let hit = self.header_bits_set(hdr, exotic);
        let check_blk = self.f.add_block();
        let store_blk = self.f.add_block();
        let done_blk = self.f.add_block();
        self.cond_br(hit, check_blk, store_blk);
        // an index at or past the length is a new key: refused by a
        // locked cell; one below it asks the element domain
        self.cur_block = check_blk;
        let len = self.f.append_inst(
            check_blk,
            InstKind::Load(Type::I64, arr_val, crate::ssa_lower::ARR_LEN_OFF),
            Type::I64,
            None,
        );
        let past = self.f.append_inst(
            check_blk,
            InstKind::ICmp(IPred::Uge, idx_val, Operand::Value(len)),
            Type::Bool,
            None,
        );
        let past_blk = self.f.add_block();
        let live_blk = self.f.add_block();
        let refuse_blk = self.f.add_block();
        self.cond_br(Operand::Value(past), past_blk, live_blk);
        self.cur_block = past_blk;
        let locked = self.header_bits_set(hdr, LOCK_BITS as i64);
        self.cond_br(locked, refuse_blk, store_blk);
        self.cur_block = live_blk;
        let refused = self.call_index_leg(INDEX_REFUSES_STORE, (arr_val, idx_val), Type::I32);
        let refused = self.f.append_inst(
            self.cur_block,
            InstKind::ICmp(IPred::Ne, refused, Operand::ConstI32(0)),
            Type::Bool,
            None,
        );
        let data_blk = self.f.add_block();
        self.cond_br(Operand::Value(refused), data_blk, store_blk);
        // an accessor index refuses only through its setter, which the
        // element kernel runs
        self.cur_block = data_blk;
        let pair_ptr = self.call_index_leg(INDEX_ACCESSOR, (arr_val, idx_val), Type::Ptr);
        let is_data = self.f.append_inst(
            data_blk,
            InstKind::ICmp(IPred::Eq, pair_ptr, Operand::ConstPtrNull),
            Type::Bool,
            None,
        );
        self.cond_br(Operand::Value(is_data), refuse_blk, store_blk);
        self.cur_block = refuse_blk;
        self.emit_refused_store(pair, done_blk);
        self.cur_block = store_blk;
        Some(done_blk)
    }

    /// The refused arm: release the pair the store would have taken,
    /// raise in strict code, and continue at `done`.
    fn emit_refused_store(&mut self, (tag, value): (Operand, Operand), done: BlockId) {
        let drop = self.intrinsics.value_drop_heap;
        match tag {
            Operand::ConstI64(t) if t != ANY_HEAP_TAG => {}
            Operand::ConstI64(_) => {
                self.f
                    .append_void(self.cur_block, InstKind::Call(drop, vec![value]));
            }
            _ => {
                let heap = self.f.append_inst(
                    self.cur_block,
                    InstKind::ICmp(IPred::Eq, tag, Operand::ConstI64(ANY_HEAP_TAG)),
                    Type::Bool,
                    None,
                );
                let drop_blk = self.f.add_block();
                let after = self.f.add_block();
                self.cond_br(Operand::Value(heap), drop_blk, after);
                self.f
                    .append_void(drop_blk, InstKind::Call(drop, vec![value]));
                self.f.set_term(drop_blk, Terminator::Br(after));
                self.cur_block = after;
            }
        }
        if !crate::ssa_lower_set_flavor::cur_fn_is_sloppy(self) {
            let msg = self.intern_string_literal("Attempted to assign to readonly property.");
            let raiser = self.intrinsics.throw_type_error_str;
            self.f.append_void(
                self.cur_block,
                InstKind::Call(raiser, vec![Operand::Value(msg)]),
            );
            self.emit_throw_check(None);
        }
        let cb = self.cur_block;
        self.f.set_term(cb, Terminator::Br(done));
    }

    /// Whether any of the header flag `bits` is set in the header word
    /// `hdr`, as one mask.
    fn header_bits_set(&mut self, hdr: crate::ssa::ValueId, bits: i64) -> Operand {
        let masked = self.f.append_inst(
            self.cur_block,
            InstKind::BinOp(
                crate::ssa::BinOp::And,
                Operand::Value(hdr),
                Operand::ConstI64(bits << FLAGS_SHIFT),
            ),
            Type::I64,
            None,
        );
        Operand::Value(self.f.append_inst(
            self.cur_block,
            InstKind::ICmp(IPred::Ne, Operand::Value(masked), Operand::ConstI64(0)),
            Type::Bool,
            None,
        ))
    }

    fn cond_br(&mut self, cond: Operand, then_blk: BlockId, else_blk: BlockId) {
        let cb = self.cur_block;
        self.f.set_term(
            cb,
            Terminator::CondBr {
                cond,
                then_blk,
                else_blk,
            },
        );
    }

    fn call_index_leg(&mut self, leg: &str, (arr, idx): (Operand, Operand), ret: Type) -> Operand {
        let leg = self.fn_table[leg];
        Operand::Value(self.f.append_inst(
            self.cur_block,
            InstKind::Call(leg, vec![arr, idx]),
            ret,
            None,
        ))
    }
}
