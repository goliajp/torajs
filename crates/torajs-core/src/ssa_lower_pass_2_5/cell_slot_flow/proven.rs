//! The tests that make a decode out of `any` exact
//! ([`Scan::proven_fit`](super::Scan::proven_fit)): a boxed adapter's
//! layout test, and a split call's class tag test
//! (`any_split::class_slot`), read back off the SSA; and the runtime
//! calls whose answer is exact ([`EXACT`]).

use crate::ssa::id_hash::{HashMap, HashSet};
use crate::ssa::{
    BinOp, BlockId, FuncId, Function, IPred, InstKind, Module, Operand, StructId, Terminator, Type,
    ValueId,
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
        (fits, exact): (&[FuncId], &[FuncId]),
    ) {
        if let InstKind::Call(fid, args) = kind {
            if let Some(v) = result
                && exact.contains(fid)
            {
                self.answered.insert(v);
            }
            if fits.contains(fid)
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
mod tests {
    use super::super::tests::{any, module, open};
    use super::{HDR_WORD_MASK, HDR_WORD_OFF};
    use crate::ssa::{
        BinOp, ClassLayoutMeta, FieldMetaSpec, Function, IPred, InstKind, Module, Operand,
        StructId, Terminator, Type,
    };

    /// Class rows 1 `{a, b}` and 2 `{x, y}` over the test module's
    /// layouts 0 `{a}`, 1 `{a, b}`, 2 `{x, y}`.
    fn rows(m: &mut Module) {
        for fields in [["a", "b"], ["x", "y"]] {
            m.class_layouts.push(ClassLayoutMeta {
                class_name: "C".into(),
                shown: None,
                child_offsets: Vec::new(),
                field_metadata: (fields.iter().enumerate())
                    .map(|(i, n)| FieldMetaSpec {
                        name: (*n).into(),
                        offset: 24 + 8 * i as u32,
                        type_tag: 1,
                    })
                    .collect(),
                is_named: true,
                is_generic: false,
                methods: Vec::new(),
            });
        }
    }

    /// Where the decode sits against the class tag test.
    #[derive(Clone, Copy, Debug)]
    enum At {
        /// The block the test enters when it holds, its one predecessor.
        Guarded,
        /// The block the test leaves for when it fails.
        Unguarded,
        /// A block both arms of the test reach.
        Join,
        /// The entry block, which the test branches back to when it
        /// holds.
        Entry,
    }

    /// An `any` decoded as a cell of layout `sid` behind the split's
    /// class tag test for `tags`, placed as `at` says.
    fn split(m: &mut Module, tags: &[u32], sid: u32, at: At) {
        let mut f = Function::new("f", Type::Void);
        let entry = f.add_block();
        let (next, wide) = (f.add_block(), f.add_block());
        let av = any(&mut f, entry);
        let bits = Operand::Value(f.append_inst(entry, InstKind::PtrToInt(av), Type::I64, None));
        let test = match at {
            At::Entry => next,
            _ => entry,
        };
        let p = f.append_inst(test, InstKind::IntToPtr(bits), Type::Ptr, None);
        let load = InstKind::Load(Type::I64, Operand::Value(p), HDR_WORD_OFF);
        let word = Operand::Value(f.append_inst(test, load, Type::I64, None));
        let and = InstKind::BinOp(BinOp::And, word, Operand::ConstI64(HDR_WORD_MASK));
        let masked = Operand::Value(f.append_inst(test, and, Type::I64, None));
        let mut hit = None;
        for &t in tags {
            let want = Operand::ConstI64((i64::from(t) << 32) | torajs_abi::Tag::Obj as i64);
            let eq = f.append_inst(
                test,
                InstKind::ICmp(IPred::Eq, masked, want),
                Type::Bool,
                None,
            );
            hit = Some(match hit {
                None => eq,
                Some(h) => {
                    let or = InstKind::BinOp(BinOp::Or, Operand::Value(h), Operand::Value(eq));
                    f.append_inst(test, or, Type::Bool, None)
                }
            });
        }
        let (then_blk, else_blk, decode) = match at {
            At::Guarded | At::Join => (next, wide, next),
            At::Unguarded => (wide, next, next),
            At::Entry => (entry, wide, entry),
        };
        let cond = Operand::Value(hit.expect("a tag"));
        let branch = Terminator::CondBr {
            cond,
            then_blk,
            else_blk,
        };
        f.set_term(test, branch);
        let cell = Type::Obj(StructId(sid));
        f.append_inst(decode, InstKind::IntToPtr(bits), cell, None);
        match at {
            At::Entry => f.set_term(entry, Terminator::Br(next)),
            _ => f.set_term(next, Terminator::Ret(None)),
        }
        match at {
            At::Join => f.set_term(wide, Terminator::Br(next)),
            _ => f.set_term(wide, Terminator::Ret(None)),
        }
        m.funcs.push(f);
    }

    #[test]
    fn a_decode_behind_a_class_tag_test_of_extending_rows_keeps_the_slot_closed() {
        for sid in [0, 1] {
            let mut m = module();
            rows(&mut m);
            split(&mut m, &[1], sid, At::Guarded);
            assert!(!open(&m)[sid as usize], "sid {sid}");
        }
    }

    #[test]
    fn a_foreign_row_or_an_unguarded_block_opens_the_slot() {
        let cases = [
            (&[2][..], At::Guarded),
            (&[1, 2][..], At::Guarded),
            (&[1][..], At::Unguarded),
            (&[1][..], At::Join),
            (&[1][..], At::Entry),
        ];
        for (tags, at) in cases {
            let mut m = module();
            rows(&mut m);
            split(&mut m, tags, 0, at);
            assert!(open(&m)[0], "tags {tags:?}, at {at:?}");
        }
    }
}
