//! What follows a sibling call's call instruction (compile/sibcall.rs):
//! the paths that hand its result, or a constant on a throw, back as
//! the return value and do nothing else.

use std::cell::RefCell;

use torajs_core::ssa::id_hash::HashMap;
use torajs_core::ssa::{
    ANY_SLOT_TAG_HEAP, Block, BlockId, Function, Inst, InstKind, Operand, Terminator, ValueId,
};

use super::throw_probe::is_throw_probe;
use super::{ModuleFacts, landing};

/// How many joins a return path may pass through.
const MAX_JOINS: u32 = 16;

/// A probe join and the value reaching it.
type ProbeKey = (BlockId, Option<ValueId>);

pub(super) struct Shape<'a, 'b> {
    pub(super) func: &'a Function,
    pub(super) blocks_by_id: &'a HashMap<u32, &'b Block>,
    pub(super) facts: &'a ModuleFacts,
    /// Answers at the probe joins, keyed by the join and the value,
    /// with the depth they were reached at: both edges of a probe go
    /// on, and the propagate edges of nested probes meet again, so
    /// without it the walk is exponential in the joins.
    pub(super) probes: RefCell<HashMap<ProbeKey, (bool, u32)>>,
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
                            .copy_of(copy, Some(r))
                            .is_some_and(|x| self.returns_through(*t, Some(x), 0))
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
                        && self.returns_through(*else_blk, Some(r), 0)
                        && self.returns_through(*then_blk, None, 0)
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether jumping to `target` hands back `v` (`None`: a constant)
    /// as the return value and does nothing else: the target is just
    /// `ret v`; or a join that copies it into the next join's value and
    /// jumps on (one join per enclosing return, once inlining has
    /// nested a tail call's body inside another's); or, at such a join,
    /// the pending-throw probe of the enclosing call, whose continue
    /// edge goes on with `v` and whose propagate edge hands back a
    /// constant. That probe reads a flag the callee leaves set only
    /// when it throws, and the caller of a sibling call tests the same
    /// flag itself.
    fn returns_through(&self, target: BlockId, v: Option<ValueId>, depth: u32) -> bool {
        let Some(j) = self.landing(target).filter(|_| depth < MAX_JOINS) else {
            return false;
        };
        let next = |t: &BlockId, v| self.returns_through(*t, v, depth + 1);
        match &j.term {
            Terminator::Ret(Some(op)) => {
                self.all_inert(&j.insts)
                    && match (v, op) {
                        (Some(v), Operand::Value(x)) => *x == v,
                        (None, op) => !matches!(op, Operand::Value(_)),
                        _ => false,
                    }
            }
            Terminator::Br(t) => match j.insts.split_last() {
                Some((copy, rest)) => {
                    self.all_inert(rest) && self.copy_of(copy, v).is_some_and(|w| next(t, Some(w)))
                }
                None => false,
            },
            Terminator::CondBr {
                cond: Operand::Value(c),
                then_blk,
                else_blk,
            } => match j.insts.as_slice() {
                [rest @ .., g, l, test] => {
                    self.all_inert(rest)
                        && is_throw_probe(g, l, test, *c)
                        && self.probe_answer((target, v), depth, || {
                            next(else_blk, v) && next(then_blk, None)
                        })
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// `walk`'s answer at the probe join `key` reached at `depth`, or
    /// one already known: a yes reached deeper holds with more joins to
    /// spare, and a no reached shallower holds with fewer.
    fn probe_answer(&self, key: ProbeKey, depth: u32, walk: impl FnOnce() -> bool) -> bool {
        if let Some(&(yes, at)) = self.probes.borrow().get(&key)
            && (if yes { at >= depth } else { at <= depth })
        {
            return yes;
        }
        let yes = walk();
        self.probes.borrow_mut().insert(key, (yes, depth));
        yes
    }

    fn landing(&self, target: BlockId) -> Option<&Block> {
        let id = landing::resolve_forwarded_target(self.blocks_by_id, target);
        self.blocks_by_id.get(&id.0).copied()
    }

    /// `%w = copy %v` (`%w = copy <constant>` for `None`) at the return
    /// type: `w`.
    fn copy_of(&self, inst: &Inst, v: Option<ValueId>) -> Option<ValueId> {
        let InstKind::Copy(ty, op) = &inst.kind else {
            return None;
        };
        let same = match (op, v) {
            (Operand::Value(r), Some(v)) => *r == v,
            (Operand::Value(_), None) => false,
            (_, v) => v.is_none(),
        };
        (same && *ty == self.func.ret).then_some(inst.result?)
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
            InstKind::Call(f, args) if Some(f.fid()) == self.facts.arith_pair => {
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
