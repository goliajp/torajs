//! What follows a sibling call's call instruction (compile/sibcall.rs):
//! the paths that hand its result, or a constant on a throw, back as
//! the return value and do nothing else.

use torajs_core::ssa::id_hash::HashMap;
use torajs_core::ssa::{
    ANY_SLOT_TAG_HEAP, Block, BlockId, Function, Inst, InstKind, Operand, Terminator, ValueId,
};

use super::throw_probe::is_throw_probe;
use super::{ModuleFacts, landing};

pub(super) struct Shape<'a, 'b> {
    pub(super) func: &'a Function,
    pub(super) blocks_by_id: &'a HashMap<u32, &'b Block>,
    pub(super) facts: &'a ModuleFacts,
}

impl Shape<'_, '_> {
    /// Whether everything after the call at `at` returns its result
    /// `r` and does nothing else.
    pub(super) fn leaves_with(&self, block: &Block, at: usize, r: ValueId) -> bool {
        let tail = &block.insts[at + 1..];
        match &block.term {
            Terminator::Ret(Some(Operand::Value(v))) => *v == r && self.all_inert(tail),
            Terminator::Br(t) => match tail.split_last() {
                Some((copy, rest)) => {
                    self.all_inert(rest)
                        && self
                            .copy_of(copy, r)
                            .is_some_and(|x| self.returns_through(*t, x))
                }
                None => false,
            },
            Terminator::CondBr {
                cond: Operand::Value(c),
                then_blk,
                else_blk,
            } => match tail {
                [rest @ .., g, l, test] => {
                    self.all_inert(rest)
                        && is_throw_probe(g, l, test, *c)
                        && self.returns_through(*else_blk, r)
                        && self.returns_constant(*then_blk)
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether jumping to `target` with `v` in hand returns `v`: the
    /// target is just `ret v`, or a join that copies `v` into the next
    /// join's value and jumps on (one join per enclosing return, once
    /// inlining has nested a tail call's body inside another's).
    fn returns_through(&self, mut target: BlockId, mut v: ValueId) -> bool {
        for _ in 0..8 {
            let Some(j) = self.landing(target) else {
                return false;
            };
            match &j.term {
                Terminator::Ret(Some(Operand::Value(x))) => {
                    return *x == v && self.all_inert(&j.insts);
                }
                Terminator::Br(next) => {
                    let Some((copy, rest)) = j.insts.split_last() else {
                        return false;
                    };
                    let Some(w) = self.copy_of(copy, v).filter(|_| self.all_inert(rest)) else {
                        return false;
                    };
                    v = w;
                    target = *next;
                }
                _ => return false,
            }
        }
        false
    }

    /// The propagate edge of a probe: nothing but a return of a
    /// constant.
    fn returns_constant(&self, target: BlockId) -> bool {
        self.landing(target).is_some_and(|j| {
            matches!(&j.term, Terminator::Ret(Some(op)) if !matches!(op, Operand::Value(_)))
                && self.all_inert(&j.insts)
        })
    }

    fn landing(&self, target: BlockId) -> Option<&Block> {
        let id = landing::resolve_forwarded_target(self.blocks_by_id, target);
        self.blocks_by_id.get(&id.0).copied()
    }

    /// `%w = copy %v` at the return type: `w`.
    fn copy_of(&self, inst: &Inst, v: ValueId) -> Option<ValueId> {
        match &inst.kind {
            InstKind::Copy(ty, Operand::Value(r)) if *r == v && *ty == self.func.ret => inst.result,
            _ => None,
        }
    }

    fn all_inert(&self, insts: &[Inst]) -> bool {
        insts.iter().all(|i| match &i.kind {
            InstKind::RcDecAny(Operand::Value(x)) => self.is_immediate(*x),
            InstKind::ThrowSignal => true,
            _ => false,
        })
    }

    /// Whether `x` is never a heap cell, so releasing it touches
    /// nothing: a box of an immediate tag, or `any` arithmetic with an
    /// operand of an immediate tag. ToNumeric of a primitive that is
    /// not a BigInt is a Number, and a BigInt beside a Number throws
    /// (§13.15.3), so the result is a number, or `undefined` with the
    /// throw pending.
    fn is_immediate(&self, x: ValueId) -> bool {
        let Some(def) = self.def_of(x) else {
            return false;
        };
        match def {
            InstKind::BoxAny(t, _) => *t != ANY_SLOT_TAG_HEAP,
            InstKind::BoxInt32(_) | InstKind::BoxF64(_) => true,
            InstKind::Call(f, args) if Some(*f) == self.facts.arith_pair => {
                let imm_tag = |i: usize| matches!(args.get(i), Some(Operand::ConstI64(t)) if *t != ANY_SLOT_TAG_HEAP);
                args.len() == 5 && (imm_tag(1) || imm_tag(3))
            }
            _ => false,
        }
    }

    fn def_of(&self, x: ValueId) -> Option<&InstKind> {
        let mut defs = (self.func.blocks.iter())
            .flat_map(|b| b.insts.iter())
            .filter(|i| i.result == Some(x));
        let def = defs.next()?;
        // a value a join assigns on several edges has no one def
        defs.next().is_none().then_some(&def.kind)
    }
}
