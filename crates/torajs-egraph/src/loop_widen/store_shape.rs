//! Recognition of a counted loop that fills array slots by index, as
//! a reserved push loop leaves it once the counters are merged:
//!
//! ```text
//! H:     [x = sitofp i] ; c = icmp slt i, K ; cond_br c, <chain>, <exit>
//! chain: straight-line blocks, each ending in `br`
//!        x = sitofp i | x = copy i | x = copy x'    slot values
//!        store_dyn_s8 x, D, i                        the one write
//!        t = add i, 1 ; i = copy t                   back to H
//! ```
//!
//! `K` and `D` are defined outside the loop, and the counter has one
//! def there besides the step. Anything else in the body (a read, a
//! call, a branch, a second write, a float op) leaves the loop alone:
//! with none of those, nothing running in the loop can move, resize
//! or read the array whose slots it writes.
//!
//! A body value other than the counter must be dead at the exit: the
//! widened path does not compute them. The header's `sitofp i` is not
//! held to that, since every way out passes through the header again.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::loop_analysis::NaturalLoop;
use torajs_core::ssa::{
    BinOp, BlockId, Function, IPred, InstKind, Operand, Terminator, Type, ValueId,
};

use super::flow::{live_in, successors};

/// What one slot holds: the counter, or the counter as an f64.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lane {
    I64,
    F64,
}

#[derive(Debug)]
pub(super) struct StorePlan {
    pub header: BlockId,
    pub entries: Vec<BlockId>,
    pub counter: ValueId,
    pub bound: Operand,
    /// the slot base: slot `i` is at `dst + 8*i`
    pub dst: Operand,
    pub lane: Lane,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// the counter's value
    Idx,
    /// the counter's value as an f64
    IdxF,
    /// `add i, 1`
    Next,
    /// `shl i, 3`, a byte offset for `store_dyn`
    Off8,
}

struct Walk<'a> {
    func: &'a Function,
    in_loop: HashSet<ValueId>,
    counter: ValueId,
    class: HashMap<ValueId, Class>,
    next: Option<ValueId>,
    stepped: bool,
    store: Option<(Operand, Lane)>,
}

pub(super) fn match_store_loop(func: &Function, lp: &NaturalLoop) -> Option<StorePlan> {
    let [latch] = lp.back_edge_sources[..] else {
        return None;
    };
    let header = &func.blocks[lp.header.0 as usize];
    let (cmp, lead) = header.insts.split_last()?;
    let (InstKind::ICmp(IPred::Slt, Operand::Value(counter), bound), Some(c)) =
        (&cmp.kind, cmp.result)
    else {
        return None;
    };
    let (counter, bound) = (*counter, *bound);
    let Terminator::CondBr {
        cond: Operand::Value(cv),
        then_blk,
        else_blk,
    } = header.term
    else {
        return None;
    };
    if cv != c || !lp.contains(&then_blk) || lp.contains(&else_blk) {
        return None;
    }
    if func.value_type(counter) != Type::I64 {
        return None;
    }
    let in_loop: HashSet<ValueId> = lp
        .body
        .iter()
        .flat_map(|b| func.blocks[b.0 as usize].insts.iter())
        .filter_map(|i| i.result)
        .collect();
    let bound_ok = match bound {
        Operand::ConstI64(_) => true,
        Operand::Value(k) => !in_loop.contains(&k) && func.value_type(k) == Type::I64,
        _ => false,
    };
    if !bound_ok || !counter_defs_ok(func, lp, counter) {
        return None;
    }
    let mut w = Walk {
        func,
        in_loop,
        counter,
        class: HashMap::default(),
        next: None,
        stepped: false,
        store: None,
    };
    w.class.insert(counter, Class::Idx);
    for inst in lead {
        match (inst.result, &inst.kind) {
            (Some(r), InstKind::SiToFp(Operand::Value(x)))
                if *x == counter && r != counter && func.value_type(r) == Type::F64 =>
            {
                w.class.insert(r, Class::IdxF).is_none().then_some(())?;
            }
            _ => return None,
        }
    }
    let body = w.walk_chain(lp, then_blk, latch)?;
    if body.len() + 1 != lp.body.len() || !w.stepped {
        return None;
    }
    let (dst, lane) = w.store?;
    let exit = else_blk;
    let mut carried: Vec<ValueId> = body
        .iter()
        .flat_map(|b| func.blocks[b.0 as usize].insts.iter())
        .filter_map(|i| i.result)
        .filter(|&v| v != counter)
        .collect();
    carried.sort_by_key(|v| v.0);
    carried.dedup();
    if carried.iter().any(|&v| live_in(func, exit, v)) {
        return None;
    }
    let entries = (0..func.blocks.len() as u32)
        .map(BlockId)
        .filter(|b| !lp.contains(b))
        .filter(|b| successors(&func.blocks[b.0 as usize].term).any(|s| s == lp.header))
        .collect();
    Some(StorePlan {
        header: lp.header,
        entries,
        counter,
        bound,
        dst,
        lane,
    })
}

/// The counter has exactly two defs: its start outside the loop and
/// its step inside.
fn counter_defs_ok(func: &Function, lp: &NaturalLoop, counter: ValueId) -> bool {
    let (mut inside, mut outside) = (0, 0);
    for b in &func.blocks {
        let n = b.insts.iter().filter(|i| i.result == Some(counter)).count();
        if lp.contains(&b.id) {
            inside += n;
        } else {
            outside += n;
        }
    }
    inside == 1 && outside == 1
}

fn is_unit_step(a: &Operand, b: &Operand, counter: ValueId) -> bool {
    matches!(
        (a, b),
        (Operand::Value(x), Operand::ConstI64(1)) | (Operand::ConstI64(1), Operand::Value(x))
            if *x == counter
    )
}

impl Walk<'_> {
    /// Walk the body from `start` to the latch; the blocks walked, or
    /// `None` off the shape.
    fn walk_chain(
        &mut self,
        lp: &NaturalLoop,
        start: BlockId,
        latch: BlockId,
    ) -> Option<Vec<BlockId>> {
        let mut seen: Vec<BlockId> = Vec::new();
        let mut cur = start;
        loop {
            if cur == lp.header || !lp.contains(&cur) || seen.contains(&cur) {
                return None;
            }
            seen.push(cur);
            let block = &self.func.blocks[cur.0 as usize];
            for inst in &block.insts {
                self.inst(inst.result, &inst.kind)?;
            }
            cur = match block.term {
                Terminator::Br(next) if next == lp.header => {
                    return (cur == latch).then_some(seen);
                }
                Terminator::Br(next) => next,
                _ => return None,
            };
        }
    }

    fn inst(&mut self, r: Option<ValueId>, kind: &InstKind) -> Option<()> {
        // nothing follows the step
        if self.stepped {
            return None;
        }
        let Some(r) = r else {
            return match kind {
                InstKind::StoreDynScaled8(val, dst, Operand::Value(idx))
                    if *idx == self.counter =>
                {
                    self.store(val, dst)
                }
                InstKind::StoreDyn(val, dst, Operand::Value(off))
                    if self.class.get(off) == Some(&Class::Off8) =>
                {
                    self.store(val, dst)
                }
                _ => None,
            };
        };
        if r == self.counter {
            let InstKind::Copy(Type::I64, Operand::Value(t)) = kind else {
                return None;
            };
            if self.next != Some(*t) {
                return None;
            }
            self.stepped = true;
            return Some(());
        }
        if self.class.contains_key(&r) {
            return None;
        }
        let (class, ty) = match kind {
            InstKind::BinOp(BinOp::Add, a, b)
                if self.next.is_none() && is_unit_step(a, b, self.counter) =>
            {
                self.next = Some(r);
                (Class::Next, Type::I64)
            }
            InstKind::BinOp(BinOp::Shl, Operand::Value(a), Operand::ConstI64(3))
                if *a == self.counter =>
            {
                (Class::Off8, Type::I64)
            }
            InstKind::SiToFp(Operand::Value(a))
                if self.class.get(a) == Some(&Class::Idx)
                    && self.func.value_type(*a) == Type::I64 =>
            {
                (Class::IdxF, Type::F64)
            }
            InstKind::Copy(Type::I64, Operand::Value(a))
                if self.class.get(a) == Some(&Class::Idx) =>
            {
                (Class::Idx, Type::I64)
            }
            InstKind::Copy(Type::F64, Operand::Value(a))
                if self.class.get(a) == Some(&Class::IdxF) =>
            {
                (Class::IdxF, Type::F64)
            }
            _ => return None,
        };
        if self.func.value_type(r) != ty {
            return None;
        }
        self.class.insert(r, class);
        Some(())
    }

    fn store(&mut self, val: &Operand, dst: &Operand) -> Option<()> {
        if self.store.is_some() {
            return None;
        }
        let Operand::Value(x) = val else {
            return None;
        };
        let lane = match self.class.get(x)? {
            Class::Idx => Lane::I64,
            Class::IdxF => Lane::F64,
            Class::Next | Class::Off8 => return None,
        };
        let Operand::Value(d) = dst else {
            return None;
        };
        if self.in_loop.contains(d) || !matches!(self.func.value_type(*d), Type::I64 | Type::Ptr) {
            return None;
        }
        self.store = Some((*dst, lane));
        Some(())
    }
}
