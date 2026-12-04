//! A length load read through the array's length cell, whose defs are
//! built on the first such read: most evaluators never make one.

use torajs_core::ssa::{Operand, ValueId};

use super::super::accum::cell_bound_after_loop;
use super::{Point, PointEval};
use crate::interval::elem_len::{LenDef, len_cells};
use crate::interval::transfer::NumFact;

impl PointEval<'_> {
    /// The tracked array whose length `r` loads, if any.
    pub(super) fn len_root(&self, r: ValueId) -> Option<ValueId> {
        if !self.len_loads.contains(&r) {
            return None;
        }
        let cells = self.len.get_or_init(|| len_cells(self.func, self.names));
        cells.reads.get(&r).copied()
    }

    /// A length load: the value the root's unique last length def
    /// left, read at that def's point. Without a unique last def, a
    /// lower bound still holds when every def that can reach the read
    /// past the lowest dominating one only lengthens the array: the
    /// typed store's out-of-bounds arm writing at the old length or
    /// beyond (`for (…) ring[i & 7] = v` over an 8-element literal).
    pub(super) fn eval_len(&self, root: ValueId, at: Point) -> Option<NumFact> {
        let sites = self.len.get()?.defs.get(&root)?;
        let points: Vec<Point> = sites.iter().map(|(p, _)| *p).collect();
        let (last, exact) = match self.unique_last_def(&points, at) {
            Some(last) => (last, true),
            None if sites.iter().any(|(_, d)| matches!(d, LenDef::Grows)) => {
                let last = self.lowest_dominating_def(&points, at)?;
                let only_grows = sites.iter().all(|(p, d)| {
                    *p == last
                        || matches!(d, LenDef::Grows)
                        || !self.def_reaches_avoiding(*p, at, last)
                });
                if !only_grows {
                    return None;
                }
                (last, false)
            }
            None => return None,
        };
        let (_, def) = sites.iter().find(|(p, _)| *p == last)?;
        let LenDef::Known(op) = def else {
            return None;
        };
        let f = self.eval_operand(op, last).or_else(|| match op {
            Operand::Value(v) => {
                cell_bound_after_loop(self.func, self.la, self, self.dom, *v, last)
            }
            _ => None,
        })?;
        Some(if exact {
            f
        } else {
            NumFact::new(f.lo, i64::MAX as i128)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::branch_fold::{BranchFoldStats, fold_in_function};
    use torajs_core::ssa::{
        BinOp, Block, BlockId, FuncId, Function, IPred, Inst, InstKind, Operand, Terminator, Type,
        ValueId, ValueInfo,
    };

    fn names() -> Vec<String> {
        vec![
            "__torajs_arr_alloc".into(),
            "__torajs_arr_typed_set_grow".into(),
            "__torajs_arr_push_unchecked".into(),
        ]
    }
    fn inst(result: Option<u32>, kind: InstKind) -> Inst {
        Inst {
            result: result.map(ValueId),
            kind,
            origin: None,
        }
    }
    fn v(id: u32) -> Operand {
        Operand::Value(ValueId(id))
    }
    fn c(n: i64) -> Operand {
        Operand::ConstI64(n)
    }
    fn cond(c: u32, t: u32, e: u32) -> Terminator {
        Terminator::CondBr {
            cond: v(c),
            then_blk: BlockId(t),
            else_blk: BlockId(e),
        }
    }

    /// `for (i = 0; i < 100; i++) ring[i & mask] = 0` over an 8-element
    /// literal, the out-of-bounds arm calling `oob`:
    ///
    ///   b0: ring=alloc; len=8; i=0       b3: oob(ring, k) → b4
    ///   b1: k=i&mask; k < len ? b2 : b3  b4: i++; i < 100 ? b1 : b5
    ///   b2: → b4                          b5: ret
    fn ring(mask: i64, oob: u32) -> Function {
        let block = |id, insts, term| Block {
            id: BlockId(id),
            insts,
            term,
        };
        Function {
            name: "f".into(),
            params: vec![],
            ret: Type::Void,
            blocks: vec![
                block(
                    0,
                    vec![
                        inst(
                            Some(0),
                            InstKind::Call(
                                torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                                vec![c(8)],
                            ),
                        ),
                        inst(None, InstKind::Store(c(8), v(0), 8)),
                        inst(Some(1), InstKind::Copy(Type::I64, c(0))),
                    ],
                    Terminator::Br(BlockId(1)),
                ),
                block(
                    1,
                    vec![
                        inst(Some(2), InstKind::BinOp(BinOp::And, v(1), c(mask))),
                        inst(Some(3), InstKind::Load(Type::I64, v(0), 8)),
                        inst(Some(4), InstKind::ICmp(IPred::Ult, v(2), v(3))),
                    ],
                    cond(4, 2, 3),
                ),
                block(2, vec![], Terminator::Br(BlockId(4))),
                block(
                    3,
                    vec![inst(
                        None,
                        InstKind::Call(
                            torajs_core::ssa::CallTarget::post_settle(FuncId(oob)),
                            vec![v(0), v(2), c(0), c(0)],
                        ),
                    )],
                    Terminator::Br(BlockId(4)),
                ),
                block(
                    4,
                    vec![
                        inst(Some(5), InstKind::BinOp(BinOp::Add, v(1), c(1))),
                        inst(Some(1), InstKind::Copy(Type::I64, v(5))),
                        inst(Some(6), InstKind::ICmp(IPred::Slt, v(1), c(100))),
                    ],
                    cond(6, 1, 5),
                ),
                block(5, vec![], Terminator::Ret(None)),
            ],
            values: (0..7)
                .map(|i| ValueInfo {
                    ty: if i == 0 { Type::Ptr } else { Type::I64 },
                    name: None,
                })
                .collect(),
            current_origin: None,
            origin: Default::default(),
        }
    }

    fn folded(mut f: Function) -> (u32, Terminator) {
        let mut stats = BranchFoldStats::default();
        fold_in_function(&mut f, &names(), None, &mut stats);
        (stats.folded, f.blocks[1].term.clone())
    }

    #[test]
    fn a_grow_arm_keeps_the_literal_length_as_a_floor() {
        let (n, term) = folded(ring(7, 1));
        assert_eq!(n, 1);
        assert_eq!(term, Terminator::Br(BlockId(2)));
    }

    #[test]
    fn an_index_past_the_floor_keeps_the_bound_test() {
        assert_eq!(folded(ring(15, 1)).0, 0);
    }

    #[test]
    fn a_kernel_with_no_modelled_length_keeps_the_bound_test() {
        assert_eq!(folded(ring(7, 2)).0, 0);
    }
}
