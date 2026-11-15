//! The tests that make a decode out of `any` exact
//! ([`Scan::proven_fit`](super::Scan::proven_fit)): a boxed adapter's
//! layout test, and a split call's class tag test
//! (`any_split::class_slot`), read back off the SSA; and the runtime
//! calls whose answer is exact ([`EXACT`]).

use crate::ssa::id_hash::{HashMap, HashSet};
use crate::ssa::{
    BinOp, BlockId, Function, IPred, InstKind, Module, Operand, StructId, Terminator, Type, ValueId,
};
use crate::ssa_lower_call_terminal::any_split::class_slot::{HDR_WORD_MASK, HDR_WORD_OFF};
use crate::ssa_lower_intrinsics_any_cast::{MEMBERS_CAST, MEMBERS_OWN_CAST, OWN_CAST};

/// The runtime calls whose answer is a cell of the slot's layout or of
/// one extending it, or null: a typed catch's take of the thrown value,
/// whose class the catch inference proved or the binding's class tag
/// test admitted (`ssa_lower_stmt_try::bind`); and the object casts
/// with no crossing flag, which pass a cell as it is only where
/// `__torajs_anyv_struct_fits` answers for it and otherwise copy into a
/// fresh cell of the slot's own layout (`torajs-anyvalue::anyv_cast`).
pub(super) const EXACT: [&str; 5] = [
    "__torajs_throw_take",
    "__torajs_anyv_cast_obj",
    MEMBERS_CAST,
    OWN_CAST,
    MEMBERS_OWN_CAST,
];

#[derive(Default)]
pub(super) struct Proven {
    /// The `any` values an adapter's layout test answered for.
    tested: HashSet<ValueId>,
    /// The answers of the [`EXACT`] calls.
    answered: HashSet<ValueId>,
    /// Each `PtrToInt` result by the value it took the bits of.
    bits_of: HashMap<ValueId, ValueId>,
    /// The bits behind each bare pointer made of them, each class word
    /// loaded through one, and each such word masked.
    ptr_of: HashMap<ValueId, ValueId>,
    word_of: HashMap<ValueId, ValueId>,
    masked_of: HashMap<ValueId, ValueId>,
    /// The bits each class tag test reads and the tags it admits: an
    /// `Eq` of a masked class word with `Tag::Obj | tag << 32`, or an
    /// `Or` of such tests of the same bits.
    admits: HashMap<ValueId, (ValueId, Vec<u32>)>,
    /// The test a block is entered on: its one predecessor branches
    /// to it when the test holds.
    entered_on: HashMap<BlockId, ValueId>,
}

impl Proven {
    /// Read one instruction of `f`, in order (a test's operands come
    /// before it in its block).
    pub(super) fn note(
        &mut self,
        f: &Function,
        result: Option<ValueId>,
        kind: &InstKind,
        (fits, exact): (&[bool], &[bool]),
    ) {
        if let InstKind::Call(fid, args) = kind {
            if let Some(v) = result
                && exact[fid.0 as usize]
            {
                self.answered.insert(v);
            }
            if fits[fid.0 as usize]
                && let Some(Operand::Value(av)) = args.first()
            {
                self.tested.insert(*av);
            }
            return;
        }
        let Some(v) = result else { return };
        match kind {
            InstKind::PtrToInt(Operand::Value(av)) => {
                self.bits_of.insert(v, *av);
            }
            InstKind::IntToPtr(Operand::Value(bits)) if f.value_type(v) == Type::Ptr => {
                self.ptr_of.insert(v, *bits);
            }
            InstKind::Load(Type::I64, Operand::Value(p), HDR_WORD_OFF) => {
                if let Some(&bits) = self.ptr_of.get(p) {
                    self.word_of.insert(v, bits);
                }
            }
            InstKind::BinOp(BinOp::And, Operand::Value(w), Operand::ConstI64(HDR_WORD_MASK)) => {
                if let Some(&bits) = self.word_of.get(w) {
                    self.masked_of.insert(v, bits);
                }
            }
            InstKind::ICmp(IPred::Eq, Operand::Value(m), Operand::ConstI64(want)) => {
                if let Some(&bits) = self.masked_of.get(m)
                    && want & 0xFFFF_FFFF == torajs_abi::Tag::Obj as i64
                {
                    self.admits.insert(v, (bits, vec![(*want >> 32) as u32]));
                }
            }
            InstKind::BinOp(BinOp::Or, Operand::Value(a), Operand::Value(b)) => {
                if let (Some((x, ta)), Some((y, tb))) = (self.admits.get(a), self.admits.get(b))
                    && x == y
                {
                    let tags = ta.iter().chain(tb).copied().collect();
                    self.admits.insert(v, (*x, tags));
                }
            }
            _ => {}
        }
    }

    /// After every instruction of `f` is noted: the block each class
    /// tag test guards. The entry block is never one: the call enters
    /// it before any branch to it runs.
    pub(super) fn entered(&mut self, f: &Function) {
        if self.admits.is_empty() {
            return;
        }
        let mut preds: HashMap<BlockId, usize> = HashMap::default();
        for b in &f.blocks {
            match &b.term {
                Terminator::Br(t) => *preds.entry(*t).or_default() += 1,
                Terminator::CondBr {
                    then_blk, else_blk, ..
                } => {
                    *preds.entry(*then_blk).or_default() += 1;
                    *preds.entry(*else_blk).or_default() += 1;
                }
                Terminator::Ret(_) | Terminator::Unreachable => {}
            }
        }
        for b in &f.blocks {
            if let Terminator::CondBr {
                cond: Operand::Value(c),
                then_blk,
                ..
            } = &b.term
                && self.admits.contains_key(c)
                && *then_blk != BlockId(0)
                && preds.get(then_blk) == Some(&1)
            {
                self.entered_on.insert(*then_blk, *c);
            }
        }
    }

    /// `v` is the answer of an [`EXACT`] call.
    pub(super) fn answered(&self, v: ValueId) -> bool {
        self.answered.contains(&v)
    }

    /// `bits` are the bits of an `any` a boxed adapter's layout test
    /// answered for.
    pub(super) fn adapter_tested(&self, bits: ValueId) -> bool {
        (self.bits_of.get(&bits)).is_some_and(|av| self.tested.contains(av))
    }

    /// Code in `block` runs only when `bits` are a `Tag::Obj` cell
    /// wearing a class tag whose row extends `sid`'s layout by prefix.
    pub(super) fn class_tested(
        &self,
        module: &Module,
        block: BlockId,
        bits: ValueId,
        sid: StructId,
    ) -> bool {
        let Some(test) = self.entered_on.get(&block) else {
            return false;
        };
        let (tested, tags) = &self.admits[test];
        let base = &module.struct_layouts[sid.0 as usize];
        let extends = |t: u32| {
            let row = (t.checked_sub(1)).and_then(|i| module.class_layouts.get(i as usize));
            row.is_some_and(|r| {
                r.field_metadata.len() >= base.len()
                    && (base.iter().zip(&r.field_metadata)).all(|((k, _), m)| *k == m.name)
            })
        };
        *tested == bits && tags.iter().all(|&t| extends(t))
    }
}

#[cfg(test)]
mod tests;
