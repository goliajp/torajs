//! A concat whose result goes straight into a string array slot takes
//! the store with it, so the slot's old cell can take the result:
//!
//! ```text
//! bX: %r = call __torajs_str_concat_lit(%a, bits, meta)
//!     %i = and %n, 7
//!     br bP
//! bP: %c = icmp ne %f, 0              ; the array header's check bits
//!     cond_br %c, bSlow, bS
//! bS: %s = shl %i, 3
//!     %o = load_dyn str, %b +%s
//!     call __torajs_str_drop(%o)
//!     store_dyn %r, %b +%s
//! ```
//!
//! becomes
//!
//! ```text
//! bX: %i = and %n, 7
//!     %r = call __torajs_str_concat_lit_over(%b, %i, %f, %a, bits, meta)
//!     br bP
//! bP: (as before)
//! bS: (the read, the release and the store are gone)
//! ```
//!
//! The kernel (`torajs-str`'s `concat_over`) stores only when `%f` is
//! zero, the case that reaches `bS`; otherwise it concats and the
//! checked path stores as before. Between the concat and the store
//! nothing runs but integer arithmetic and the one compare, so moving
//! the concat to the end of `bX` and the store into it changes no
//! order anyone can see. `bS` is reached only through `bP` and `bP`
//! only from `bX`, and none of the values the store reads is defined
//! again on the way, so the kernel sees the slot the store would have
//! written. The released old value has no other reader.
//!
//! A concat whose operands do not change across its loop is left as it
//! is: `concat_licm` builds it once before the loop and the store keeps
//! the one cell, which beats any per-iteration kernel.
//!
//! Only the borrowing concats are taken, `__torajs_str_concat_lit` and
//! `__torajs_str_concat`; their `_over` forms are declared the first
//! time a site is found, so a program without one pays nothing.

use torajs_core::ssa::{
    BinOp, BlockId, FnName, FuncId, Function, IPred, Inst, InstKind, Kernel, Module, Operand,
    Terminator, Type, ValueId, visit_value_operands,
};

use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::loop_analysis::LoopAnalysis;

use crate::id_hash::HashMap;

const CONCAT_LIT: &str = "__torajs_str_concat_lit";
const CONCAT: &str = "__torajs_str_concat";
const DROP: &str = "__torajs_str_drop";
const CONCAT_LIT_OVER: &str = "__torajs_str_concat_lit_over";
const CONCAT_OVER: &str = "__torajs_str_concat_over";

/// The concat kernels this pass takes, and the release the store makes.
struct Ids {
    concat_lit: Option<FuncId>,
    concat: Option<FuncId>,
    drop: FuncId,
}

/// One site: the concat at `insts[at]` of block `x`, whose store opens
/// block `s`.
struct Site {
    x: usize,
    at: usize,
    s: usize,
    /// the `shl` that only the store read, removed with it
    shl_dead: bool,
    base: ValueId,
    idx: ValueId,
    guard: ValueId,
    lit: bool,
}

/// Rewrite every site in the module; answers how many.
pub(super) fn fuse_slot_stores(module: &mut Module) -> u32 {
    let find = |name: &str| crate::func_ids::find(module, name);
    let Some(drop) = find(DROP) else {
        return 0;
    };
    let ids = Ids {
        concat_lit: find(CONCAT_LIT),
        concat: find(CONCAT),
        drop,
    };
    if ids.concat_lit.is_none() && ids.concat.is_none() {
        return 0;
    }
    let plans: Vec<(usize, Vec<Site>)> = module
        .funcs
        .iter()
        .enumerate()
        .map(|(fi, f)| (fi, sites(f, &ids)))
        .filter(|(_, s)| !s.is_empty())
        .collect();
    if plans.is_empty() {
        return 0;
    }
    let lit_taken = crate::func_ids::has_non_kernel(module, CONCAT_LIT_OVER);
    let cat_taken = crate::func_ids::has_non_kernel(module, CONCAT_OVER);
    let mut lit_over = None;
    let mut cat_over = None;
    let mut fused = 0;
    for (fi, sites) in plans {
        for site in sites.into_iter().rev() {
            if (site.lit && lit_taken) || (!site.lit && cat_taken) {
                continue;
            }
            let over = if site.lit {
                *lit_over.get_or_insert_with(|| declare(module, CONCAT_LIT_OVER, 3))
            } else {
                *cat_over.get_or_insert_with(|| declare(module, CONCAT_OVER, 2))
            };
            rewrite(&mut module.funcs[fi], site, over);
            fused += 1;
        }
    }
    fused
}

/// Declare `name(base, idx, guard, <operands>) -> str` with `operands`
/// trailing i64 / str parameters as the concat it stands for takes.
fn declare(module: &mut Module, name: &'static str, operands: usize) -> Kernel {
    let mut f = Function::new(FnName::from_static(name), Type::Str);
    for ty in [Type::Ptr, Type::I64, Type::I64, Type::Str] {
        f.add_unnamed_param(ty);
    }
    let rest = if operands == 3 {
        [Type::I64, Type::I64].as_slice()
    } else {
        [Type::Str].as_slice()
    };
    for &ty in rest {
        f.add_unnamed_param(ty);
    }
    Kernel::declare_outside_table(module, f)
}

/// What a site check reads off its function.
struct Shape<'f> {
    func: &'f Function,
    ids: &'f Ids,
    index: HashMap<BlockId, usize>,
    preds: Vec<u32>,
    uses: HashMap<ValueId, u32>,
}

/// Every site in `func`, in block order; at most one per block, and
/// none whose concat block is another site's store block.
fn sites(func: &Function, ids: &Ids) -> Vec<Site> {
    let calls_concat = func
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .any(|i| concat_of(i, ids).is_some());
    if !calls_concat {
        return Vec::new();
    }
    let shape = Shape::new(func, ids);
    let mut out: Vec<Site> = Vec::new();
    for (x, block) in func.blocks.iter().enumerate() {
        let Terminator::Br(p_id) = block.term else {
            continue;
        };
        let Some(&p) = shape.index.get(&p_id) else {
            continue;
        };
        let found = block.insts.iter().enumerate().rev().find_map(|(at, inst)| {
            let lit = concat_of(inst, ids)?;
            Some((at, lit))
        });
        let Some((at, lit)) = found else { continue };
        if let Some(site) = shape.site_at(x, at, p, lit) {
            out.push(site);
        }
    }
    let stores: Vec<usize> = out.iter().map(|s| s.s).collect();
    out.retain(|s| !stores.contains(&s.x));
    let mut loops = None;
    out.retain(|s| match on_cycle(&shape, s) {
        Some(invariant) => !invariant,
        None => {
            let loops = loops
                .get_or_insert_with(|| LoopAnalysis::compute(func, &DominatorTree::compute(func)));
            !loop_invariant(func, loops, s)
        }
    });
    out
}

impl<'f> Shape<'f> {
    fn new(func: &'f Function, ids: &'f Ids) -> Self {
        let index: HashMap<_, _> = func
            .blocks
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id, i))
            .collect();
        let mut preds = vec![0u32; func.blocks.len()];
        for b in &func.blocks {
            let mut count = |id| {
                if let Some(&i) = index.get(&id) {
                    preds[i] += 1;
                }
            };
            match b.term {
                Terminator::Br(t) => count(t),
                Terminator::CondBr {
                    then_blk, else_blk, ..
                } => {
                    count(then_blk);
                    count(else_blk);
                }
                _ => {}
            }
        }
        let mut uses: HashMap<ValueId, u32> = HashMap::default();
        for b in &func.blocks {
            for inst in &b.insts {
                visit_value_operands(&inst.kind, |v| *uses.entry(v).or_insert(0) += 1);
            }
            super::visit_terminator_values(&b.term, |v| *uses.entry(v).or_insert(0) += 1);
        }
        Shape {
            func,
            ids,
            index,
            preds,
            uses,
        }
    }
}

/// What the control flow alone says before any loop analysis: `Some(false)`
/// when the concat's block is on no cycle, so no loop surrounds it;
/// `Some(true)` when it is but no operand is defined on a cycle through it,
/// so every operand is defined outside every loop around it; `None` when
/// an operand is, and only the innermost loop can tell. An operand's
/// definition dominates the concat, so one reachable from the concat's
/// block lies on a cycle through it.
fn on_cycle(shape: &Shape, site: &Site) -> Option<bool> {
    let func = shape.func;
    let mut seen = vec![false; func.blocks.len()];
    let mut work = vec![site.x];
    while let Some(b) = work.pop() {
        let mut visit = |id| {
            if let Some(&i) = shape.index.get(&id)
                && !seen[i]
            {
                seen[i] = true;
                work.push(i);
            }
        };
        match func.blocks[b].term {
            Terminator::Br(t) => visit(t),
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => {
                visit(then_blk);
                visit(else_blk);
            }
            _ => {}
        }
    }
    if !seen[site.x] {
        return Some(false);
    }
    let InstKind::Call(_, args) = &func.blocks[site.x].insts[site.at].kind else {
        return None;
    };
    let on_cycle = func
        .blocks
        .iter()
        .zip(&seen)
        .filter(|(_, s)| **s)
        .flat_map(|(b, _)| &b.insts)
        .any(|i| i.result.is_some_and(|r| args.contains(&Operand::Value(r))));
    (!on_cycle).then_some(true)
}

/// Whether every operand of the site's concat is defined outside the
/// innermost loop around it: the concat is `concat_licm`'s to build
/// once. Outside any loop there is nothing to hoist it out of.
fn loop_invariant(func: &Function, loops: &LoopAnalysis, site: &Site) -> bool {
    let x = func.blocks[site.x].id;
    let Some(lp) = loops
        .loops()
        .iter()
        .filter(|l| l.contains(&x))
        .min_by_key(|l| l.body.len())
    else {
        return false;
    };
    let InstKind::Call(_, args) = &func.blocks[site.x].insts[site.at].kind else {
        return true;
    };
    args.iter().all(|a| match a {
        Operand::Value(v) => func
            .blocks
            .iter()
            .filter(|b| lp.contains(&b.id))
            .all(|b| b.insts.iter().all(|i| i.result != Some(*v))),
        _ => true,
    })
}

/// Whether `inst` is one of the taken concats with a result: `Some(true)`
/// for the literal form.
fn concat_of(inst: &Inst, ids: &Ids) -> Option<bool> {
    let InstKind::Call(fid, args) = &inst.kind else {
        return None;
    };
    inst.result?;
    if Some(fid.fid()) == ids.concat_lit && args.len() == 3 {
        Some(true)
    } else if Some(fid.fid()) == ids.concat && args.len() == 2 {
        Some(false)
    } else {
        None
    }
}

impl Shape<'_> {
    /// The site the concat at `insts[at]` of block `x` opens, branching to
    /// block `p`, when every condition in the module doc holds.
    fn site_at(&self, x: usize, at: usize, p: usize, lit: bool) -> Option<Site> {
        let Shape {
            func,
            ids,
            index,
            preds,
            uses,
        } = self;
        let xb = &func.blocks[x];
        let concat = &xb.insts[at];
        let r = concat.result?;
        let InstKind::Call(_, args) = &concat.kind else {
            return None;
        };
        let tail = &xb.insts[at + 1..];
        // integer arithmetic only after the concat, none of it reading the
        // result or defining an operand again
        let mut defined: Vec<ValueId> = Vec::new();
        for inst in tail {
            if !matches!(inst.kind, InstKind::BinOp(..) | InstKind::ICmp(..)) {
                return None;
            }
            let mut reads_r = false;
            visit_value_operands(&inst.kind, |v| reads_r |= v == r);
            if reads_r {
                return None;
            }
            defined.extend(inst.result);
        }
        if args
            .iter()
            .any(|a| matches!(a, Operand::Value(v) if defined.contains(v)))
        {
            return None;
        }
        let pb = &func.blocks[p];
        if p == x || preds[p] != 1 || pb.insts.len() != 1 {
            return None;
        }
        let InstKind::ICmp(IPred::Ne, Operand::Value(guard), Operand::ConstI64(0)) =
            pb.insts[0].kind
        else {
            return None;
        };
        let c = pb.insts[0].result?;
        let Terminator::CondBr {
            cond: Operand::Value(cond),
            else_blk,
            ..
        } = pb.term
        else {
            return None;
        };
        let s = *index.get(&else_blk)?;
        if cond != c || preds[s] != 1 || s == x || s == p {
            return None;
        }
        let sb = &func.blocks[s];
        let [shl, load, drop, store, ..] = sb.insts.as_slice() else {
            return None;
        };
        let InstKind::BinOp(BinOp::Shl, Operand::Value(idx), Operand::ConstI64(3)) = shl.kind
        else {
            return None;
        };
        let off = shl.result?;
        let InstKind::LoadDyn(Type::Str, Operand::Value(base), Operand::Value(off2)) = load.kind
        else {
            return None;
        };
        let old = load.result?;
        let releases_old = matches!(&drop.kind,
        InstKind::Call(fid, a) if fid.fid() == ids.drop && a.as_slice() == [Operand::Value(old)])
            && drop.result.is_none();
        let stores_r = store.kind
            == InstKind::StoreDyn(Operand::Value(r), Operand::Value(base), Operand::Value(off));
        if off2 != off || !releases_old || !stores_r || uses.get(&old) != Some(&1) {
            return None;
        }
        // the call lands after the tail, so the tail may define what it
        // reads (`%i = and %n, 7`); nothing between the call and the store
        // may, and the result keeps its one definition
        if defined.contains(&r) || [guard, base, idx].iter().any(|v| [c, off, old].contains(v)) {
            return None;
        }
        Some(Site {
            x,
            at,
            s,
            shl_dead: uses.get(&off) == Some(&2),
            base,
            idx,
            guard,
            lit,
        })
    }
}

/// Apply one site: the concat moves to the end of its block as the
/// `_over` call, and the store's read, release and store go.
fn rewrite(func: &mut Function, site: Site, over: Kernel) {
    let concat = func.blocks[site.x].insts.remove(site.at);
    let InstKind::Call(_, args) = concat.kind else {
        unreachable!("a site starts at a call");
    };
    let mut call_args = vec![
        Operand::Value(site.base),
        Operand::Value(site.idx),
        Operand::Value(site.guard),
    ];
    call_args.extend(args);
    func.blocks[site.x].insts.push(Inst {
        result: concat.result,
        kind: InstKind::call(over, call_args),
        origin: concat.origin,
    });
    let s = &mut func.blocks[site.s].insts;
    let first = if site.shl_dead { 0 } else { 1 };
    s.drain(first..4);
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::test_support::call_to;

    const BITS: i64 = 0x78;
    const META: i64 = 0x1012;

    fn inst(result: Option<u32>, kind: InstKind) -> Inst {
        Inst {
            result: result.map(ValueId),
            kind,
            origin: None,
        }
    }

    fn concat_lit_of(result: u32, a: u32) -> Inst {
        inst(
            Some(result),
            call_to(
                STR_CONCAT_LIT,
                vec![v(a), Operand::ConstI64(BITS), Operand::ConstI64(META)],
            ),
        )
    }

    fn and7(result: u32, x: u32) -> Inst {
        inst(
            Some(result),
            InstKind::BinOp(BinOp::And, v(x), Operand::ConstI64(7)),
        )
    }

    /// The store block: `%6 = shl %2, 3`, `%7 = load_dyn str, %8 +%6`,
    /// `drop %7`, `store_dyn %stored, %8 +%6`.
    fn store_block(stored: u32) -> Vec<Inst> {
        vec![
            inst(
                Some(6),
                InstKind::BinOp(BinOp::Shl, v(2), Operand::ConstI64(3)),
            ),
            inst(Some(7), InstKind::LoadDyn(Type::Str, v(8), v(6))),
            drop_of(7),
            inst(None, InstKind::StoreDyn(v(stored), v(8), v(6))),
        ]
    }

    /// `b0` = `x` then `br b1`; `b1` = `%4 = icmp ne %5, 0`, branching to
    /// the slow `b2` or the store block `b3` = `s`.
    fn module(x: Vec<Inst>, s: Vec<Inst>) -> Module {
        let guard = inst(
            Some(4),
            InstKind::ICmp(IPred::Ne, v(5), Operand::ConstI64(0)),
        );
        let mut m = module_with_blocks(vec![x, vec![guard], vec![], s], Terminator::Ret(None));
        let body = &mut m.funcs[BODY];
        body.blocks[1].term = Terminator::CondBr {
            cond: v(4),
            then_blk: BlockId(2),
            else_blk: BlockId(3),
        };
        body.blocks[2].term = Terminator::Ret(None);
        m
    }

    fn the_shape() -> Module {
        module(vec![concat_lit_of(1, 0), and7(2, 3)], store_block(1))
    }

    #[test]
    fn a_literal_concat_takes_the_store_behind_it() {
        let mut m = the_shape();
        assert_eq!(fuse_slot_stores(&mut m), 1);
        let over = FuncId(BODY as u32 + 1);
        assert!(m.kernel(over).is_some());
        assert_eq!(m.funcs[over.0 as usize].name, CONCAT_LIT_OVER);
        assert_eq!(m.funcs[over.0 as usize].params.len(), 6);
        let body = &m.funcs[BODY];
        assert_eq!(body.blocks[0].insts.len(), 2);
        assert_eq!(body.blocks[0].insts[0], and7(2, 3));
        assert_eq!(
            body.blocks[0].insts[1],
            inst(
                Some(1),
                call_to(
                    over,
                    vec![
                        v(8),
                        v(2),
                        v(5),
                        v(0),
                        Operand::ConstI64(BITS),
                        Operand::ConstI64(META)
                    ]
                )
            )
        );
        assert!(
            body.blocks[3].insts.is_empty(),
            "read, release, store and shl are gone"
        );
        assert_eq!(
            body.blocks[1].insts.len(),
            1,
            "the guard stays for the slow path"
        );
    }

    #[test]
    fn a_general_concat_takes_the_general_form() {
        let mut m = module(vec![concat(1, 0, 9), and7(2, 3)], store_block(1));
        assert_eq!(fuse_slot_stores(&mut m), 1);
        let over = FuncId(BODY as u32 + 1);
        assert_eq!(m.funcs[over.0 as usize].name, CONCAT_OVER);
        assert_eq!(m.funcs[over.0 as usize].params.len(), 5);
        assert_eq!(calls(&m, 0), vec![(over, Some(1), vec![8, 2, 5, 0, 9])]);
    }

    #[test]
    fn a_shift_read_elsewhere_stays() {
        let mut s = store_block(1);
        s.push(inst(Some(10), InstKind::BinOp(BinOp::Add, v(6), v(6))));
        let mut m = module(vec![concat_lit_of(1, 0), and7(2, 3)], s);
        assert_eq!(fuse_slot_stores(&mut m), 1);
        let s = &m.funcs[BODY].blocks[3].insts;
        assert_eq!(s.len(), 2);
        assert!(matches!(s[0].kind, InstKind::BinOp(BinOp::Shl, ..)));
    }

    fn untouched(mut m: Module) {
        let before = m.clone();
        assert_eq!(fuse_slot_stores(&mut m), 0);
        assert_eq!(m.funcs.len(), before.funcs.len(), "nothing declared");
        assert_eq!(m.funcs[BODY], before.funcs[BODY]);
    }

    #[test]
    fn a_call_after_the_concat_keeps_it() {
        untouched(module(
            vec![concat_lit_of(1, 0), and7(2, 3), drop_of(11)],
            store_block(1),
        ));
    }

    #[test]
    fn a_read_of_the_result_before_the_store_keeps_it() {
        let read = inst(
            Some(2),
            InstKind::BinOp(BinOp::Add, v(1), Operand::ConstI64(0)),
        );
        untouched(module(vec![concat_lit_of(1, 0), read], store_block(1)));
    }

    #[test]
    fn an_operand_defined_again_after_the_concat_keeps_it() {
        untouched(module(
            vec![concat_lit_of(1, 0), and7(2, 3), and7(0, 3)],
            store_block(1),
        ));
    }

    #[test]
    fn a_guard_block_doing_more_keeps_it() {
        let mut m = the_shape();
        m.funcs[BODY].blocks[1].insts.push(and7(12, 3));
        untouched(m);
    }

    #[test]
    fn a_store_block_with_another_way_in_keeps_it() {
        let mut m = the_shape();
        m.funcs[BODY].blocks[2].term = Terminator::Br(BlockId(3));
        untouched(m);
    }

    #[test]
    fn an_old_value_read_again_keeps_it() {
        let mut s = store_block(1);
        s.push(drop_of(7));
        untouched(module(vec![concat_lit_of(1, 0), and7(2, 3)], s));
    }

    #[test]
    fn a_store_of_another_value_keeps_it() {
        untouched(module(
            vec![concat_lit_of(1, 0), and7(2, 3)],
            store_block(13),
        ));
    }

    #[test]
    fn a_fast_path_on_the_then_side_keeps_it() {
        let mut m = the_shape();
        m.funcs[BODY].blocks[1].term = Terminator::CondBr {
            cond: v(4),
            then_blk: BlockId(3),
            else_blk: BlockId(2),
        };
        untouched(m);
    }

    /// [`the_shape`] with the store block branching back to the concat
    /// block, `%0` defined in the loop when `varying`.
    fn in_a_loop(varying: bool) -> Module {
        let mut x = vec![concat_lit_of(1, 0), and7(2, 3)];
        if varying {
            x.insert(0, and7(0, 3));
        }
        let mut m = module(x, store_block(1));
        m.funcs[BODY].blocks[3].term = Terminator::CondBr {
            cond: v(4),
            then_blk: BlockId(0),
            else_blk: BlockId(2),
        };
        m
    }

    #[test]
    fn a_concat_of_operands_the_loop_does_not_change_is_left_to_hoisting() {
        untouched(in_a_loop(false));
        let mut m = in_a_loop(true);
        assert_eq!(fuse_slot_stores(&mut m), 1);
    }

    /// What [`on_cycle`] answers for the one site of `m`'s body, whose
    /// concat is `insts[at]` of the first block.
    fn cycle_answer(m: &Module, at: usize) -> Option<bool> {
        let find = |name: &str| crate::func_ids::find(m, name);
        let ids = Ids {
            concat_lit: find(CONCAT_LIT),
            concat: find(CONCAT),
            drop: find(DROP).unwrap(),
        };
        let shape = Shape::new(&m.funcs[BODY], &ids);
        let site = shape.site_at(0, at, 1, true).unwrap();
        on_cycle(&shape, &site)
    }

    #[test]
    fn only_an_operand_defined_on_the_loop_asks_for_loop_analysis() {
        assert_eq!(cycle_answer(&the_shape(), 0), Some(false));
        assert_eq!(cycle_answer(&in_a_loop(false), 0), Some(true));
        assert_eq!(cycle_answer(&in_a_loop(true), 1), None);
    }

    #[test]
    fn a_guard_tested_for_zero_keeps_it() {
        let mut m = the_shape();
        m.funcs[BODY].blocks[1].insts[0].kind =
            InstKind::ICmp(IPred::Eq, v(5), Operand::ConstI64(0));
        untouched(m);
    }
}
