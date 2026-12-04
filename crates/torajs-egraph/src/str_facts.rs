//! What a Str value is known to be from its definition alone.
//!
//! A value with exactly one def is followed back through `copy str`
//! (and, for a lower bound, a concat's left operand) to a
//! `static_str_ref`: a literal cell is never NULL and holds
//! `module.strings[id].length` code units, the same count the runtime
//! header stores (a UTF-16 literal counts each half of a surrogate
//! pair). A value with more than one def says nothing, even when every
//! def is a literal: a phi-destructed cell is also set on the paths
//! that leave it undefined or NULL.

use torajs_core::ssa::{FuncId, Function, InstKind, Operand, StringLiteral, Type, ValueId};

/// How many copies and concats deep a value is followed.
const MAX_DEPTH: u32 = 8;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StrFact {
    pub non_null: bool,
    /// The exact length in code units.
    pub len: Option<u32>,
}

/// The literal lengths of a module, read by id.
pub(crate) fn literal_lens(strings: &[StringLiteral]) -> Vec<u32> {
    strings.iter().map(|s| s.length).collect()
}

/// Each value's single def in one function.
pub(crate) struct StrFacts<'a> {
    /// Per value id, its def when it has exactly one.
    single: Vec<Option<&'a InstKind>>,
    lens: &'a [u32],
    /// `__torajs_str_concat`, whose answer is at least as long as its
    /// left operand.
    concat: Option<FuncId>,
}

impl<'a> StrFacts<'a> {
    pub fn of(func: &'a Function, lens: &'a [u32], concat: Option<FuncId>) -> Self {
        // a def count per value: 0 none, 1 single, 2 more
        let mut count: Vec<u8> = vec![0; func.values.len()];
        let mut single: Vec<Option<&InstKind>> = vec![None; func.values.len()];
        for inst in func.blocks.iter().flat_map(|b| &b.insts) {
            if let Some(r) = inst.result {
                let i = r.0 as usize;
                count[i] = count[i].saturating_add(1);
                single[i] = (count[i] == 1).then_some(&inst.kind);
            }
        }
        Self {
            single,
            lens,
            concat,
        }
    }

    pub fn def(&self, v: ValueId) -> Option<&'a InstKind> {
        self.single.get(v.0 as usize).copied().flatten()
    }

    fn literal(&self, v: ValueId, depth: u32) -> Option<u32> {
        if depth > MAX_DEPTH {
            return None;
        }
        match self.def(v)? {
            InstKind::StaticStrRef(id) => self.lens.get(id.0 as usize).copied(),
            InstKind::Copy(Type::Str, Operand::Value(x)) => self.literal(*x, depth + 1),
            _ => None,
        }
    }

    /// What the Str operand `op` is known to be.
    pub fn fact(&self, op: &Operand) -> StrFact {
        let Operand::Value(v) = op else {
            return StrFact::default();
        };
        match self.literal(*v, 0) {
            Some(len) => StrFact {
                non_null: true,
                len: Some(len),
            },
            None => StrFact::default(),
        }
    }

    /// The fewest code units the Str value `v` can hold: a literal's
    /// length, or for a concat its left operand's (a NULL side reads
    /// as the text "null", and past the longest string the kernel
    /// raises a RangeError and answers its left operand).
    pub fn min_len(&self, v: ValueId) -> u32 {
        self.min_len_at(v, 0)
    }

    fn min_len_at(&self, v: ValueId, depth: u32) -> u32 {
        if depth > MAX_DEPTH {
            return 0;
        }
        match self.def(v) {
            Some(InstKind::StaticStrRef(id)) => self.lens.get(id.0 as usize).copied().unwrap_or(0),
            Some(InstKind::Copy(Type::Str, Operand::Value(x))) => self.min_len_at(*x, depth + 1),
            Some(InstKind::Call(f, args)) if Some(f.fid()) == self.concat => match args.first() {
                Some(Operand::Value(a)) => self.min_len_at(*a, depth + 1),
                _ => 0,
            },
            _ => 0,
        }
    }
}
