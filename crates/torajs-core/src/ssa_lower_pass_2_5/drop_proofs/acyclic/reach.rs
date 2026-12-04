//! What may reach a private cell, and which cells nothing reaches yet.

use crate::ssa::{InstKind, Operand};

use super::{Private, is};

impl Private<'_> {
    /// `private`, every load of a slot some store may put a private
    /// cell in, every read of an own-sid field of a cell that may be
    /// private (a fresh cell's field may hold one), and the copies of
    /// those.
    pub(super) fn maybe_private(&self, i: usize, private: &[bool]) -> Vec<bool> {
        let f = &self.module.funcs[i];
        let all = self.shared.slots(i);
        let mut maybe = private.to_vec();
        loop {
            let mut moved = false;
            for inst in f.blocks.iter().flat_map(|b| &b.insts) {
                let Some(r) = inst.result.filter(|r| !maybe[r.0 as usize]) else {
                    continue;
                };
                let yes = match &inst.kind {
                    // a store at any offset of the slot may put the cell there
                    InstKind::Load(_, Operand::Value(p), _) if all.contains_key(p) => {
                        all[p].stores.iter().any(|v| is(&maybe, v))
                    }
                    InstKind::Load(_, b @ Operand::Value(bv), off)
                        if f.value_type(*bv) == self.own && self.offs.contains(off) =>
                    {
                        is(&maybe, b)
                    }
                    InstKind::Copy(_, o) | InstKind::Identity(o) => is(&maybe, o),
                    _ => false,
                };
                if yes {
                    maybe[r.0 as usize] = true;
                    moved = true;
                }
            }
            if !moved {
                return maybe;
            }
        }
    }

    /// The store at `(b, k)` of function `i` writes `v` into a fresh `p`:
    /// an allocation earlier in block `b`, used since only as the
    /// pointer of loads and stores, and `v` is not `p`.
    pub(super) fn fresh(&self, i: usize, (b, k): (usize, usize), p: &Operand, v: &Operand) -> bool {
        let Operand::Value(pv) = *p else {
            return false;
        };
        if *v == *p {
            return false;
        }
        let insts = &self.module.funcs[i].blocks[b].insts[..k];
        let Some(a) = insts.iter().rposition(|inst| inst.result == Some(pv)) else {
            return false;
        };
        let alloc =
            matches!(&insts[a].kind, InstKind::Call(t, _) if Some(t.0 as usize) == self.alloc);
        alloc
            && insts[a + 1..].iter().all(|inst| match &inst.kind {
                InstKind::Store(sv, Operand::Value(_), _) if *sv == *p => false,
                InstKind::Store(_, Operand::Value(_), _)
                | InstKind::Load(_, Operand::Value(_), _) => true,
                k => {
                    let mut ok = true;
                    crate::ssa::visit_value_operands(k, |v| ok &= v != pv);
                    ok
                }
            })
    }
}
