//! Scaled-addressing fold — `LoadDyn(ty, base, Shl(idx, 3))` /
//! `StoreDyn(val, base, Shl(idx, 3))` become the `LoadDynScaled8` /
//! `StoreDynScaled8` forms and the standalone shift dies (S7 knife
//! c2). aarch64's register-offset addressing does the ×8 inside the
//! AGU (`LDR Xd, [Xn, Xm, LSL #3]`), so the shift that array-index
//! lowering (`emit_arr_slot_byte_offset`) puts on the address
//! dependency chain every loop iteration disappears entirely.
//!
//! Conditions, all load-bearing:
//!
//! * The scale is exactly ×8 — spelled `Shl(x, 3)` or `Mul(x, 8)`
//!   (index lowering emits both) — because the scaled register form
//!   requires shift == log2(access width) and every DynScaled8
//!   access is 8 bytes. The Any-array 16-byte stride (`Shl(i, 4)`)
//!   is NOT foldable on aarch64 and keeps the plain form.
//! * EVERY use of the shift result is the offset operand of an
//!   8-byte dyn access (counted across every inst operand and
//!   terminator in the function). A load and a store of the same slot
//!   (`xs[i] = f(xs[i])`) share one shift; all of them fold and the
//!   shift dies. With any other use (arithmetic, a stored value, a
//!   base) the shift must be materialized anyway: folding the accesses
//!   saves no instruction and only stretches the index's live range
//!   alongside the shift's, so nothing folds.
//! * The index still holds the shifted value at every access. The
//!   SSA here is not strict (a counter cell is re-assigned by `Copy`),
//!   so an index defined more than once folds only when the shift and
//!   all its accesses sit in one block with no def of the index
//!   between them: `xs[i] = 7 + i++` computes the slot before `i`
//!   steps, and the store must not read the stepped `i`.
//!
//! Runs before regalloc (it is an SSA→SSA rewrite), so liveness for
//! the shift's own operand is recomputed downstream and stays exact —
//! the codegen-level peephole alternative was rejected precisely
//! because the operand's live range ends at the shift under the
//! already-fixed assignment.

use crate::id_hash::HashMap;

use torajs_core::ssa::{
    BinOp, Function, InstKind, Module, Operand, ValueId, visit_terminator_values,
    visit_value_operands,
};

#[derive(Debug, Default)]
pub struct ScaledAddrStats {
    pub folded_loads: usize,
    pub folded_stores: usize,
}

pub fn fold_scaled_addresses(module: &mut Module) -> ScaledAddrStats {
    let mut stats = ScaledAddrStats::default();
    for func in &mut module.funcs {
        fold_function(func, &mut stats);
    }
    stats
}

fn fold_function(func: &mut Function, stats: &mut ScaledAddrStats) {
    // Pass 1 — use counts over every operand position, terminators
    // included (missing one would delete a shift something still
    // reads), and the `Shl(x, 3)` def sites.
    let mut uses: HashMap<ValueId, usize> = HashMap::default();
    let mut shl3_defs: HashMap<ValueId, Shift> = HashMap::default();
    for (bi, block) in func.blocks.iter().enumerate() {
        for (ii, inst) in block.insts.iter().enumerate() {
            visit_value_operands(&inst.kind, |v| *uses.entry(v).or_insert(0) += 1);
            // `i << 3` and `i * 8` are the same ×8 under two's-
            // complement wrap; index lowering emits both spellings
            // (Shl on the read path, Mul on the mutator path).
            let scaled_idx = match &inst.kind {
                InstKind::BinOp(BinOp::Shl, x, Operand::ConstI64(3)) => Some(x),
                InstKind::BinOp(BinOp::Mul, x, Operand::ConstI64(8))
                | InstKind::BinOp(BinOp::Mul, Operand::ConstI64(8), x) => Some(x),
                _ => None,
            };
            if let Some(x) = scaled_idx
                && let Some(result) = inst.result
            {
                shl3_defs.insert(
                    result,
                    Shift {
                        at: (bi, ii),
                        idx: *x,
                        accesses: Vec::new(),
                    },
                );
            }
        }
        visit_terminator_values(&block.term, |v| *uses.entry(v).or_insert(0) += 1);
    }
    if shl3_defs.is_empty() {
        return;
    }

    // Pass 2 — the dyn accesses each shift feeds as offset, and the
    // def counts of the shifts and their indices (params count once).
    let mut defs: HashMap<ValueId, u32> = HashMap::default();
    for (v, shift) in &shl3_defs {
        defs.insert(*v, 0);
        if let Operand::Value(x) = shift.idx {
            defs.insert(x, 0);
        }
    }
    for p in &func.params {
        if let Some(n) = defs.get_mut(p) {
            *n += 1;
        }
    }
    for (bi, block) in func.blocks.iter().enumerate() {
        for (ii, inst) in block.insts.iter().enumerate() {
            if let Some(r) = inst.result
                && let Some(n) = defs.get_mut(&r)
            {
                *n += 1;
            }
            if let Some(v) = dyn_offset(&inst.kind)
                && let Some(shift) = shl3_defs.get_mut(&v)
            {
                shift.accesses.push((bi, ii));
            }
        }
    }
    // A shift redefined somewhere is not a single value; leave it.
    shl3_defs.retain(|v, _| defs[v] == 1);

    // Pass 3 — rewrite the accesses of each shift whose every use is
    // one of them and whose index is unchanged at each.
    let mut dead: Vec<(usize, usize)> = Vec::new();
    for (v, shift) in &shl3_defs {
        if uses.get(v) != Some(&shift.accesses.len()) || !index_unchanged(func, &defs, shift) {
            continue;
        }
        for &(bi, ii) in &shift.accesses {
            let inst = &mut func.blocks[bi].insts[ii];
            match &inst.kind {
                InstKind::LoadDyn(ty, base, _) => {
                    inst.kind = InstKind::LoadDynScaled8(*ty, *base, shift.idx);
                    stats.folded_loads += 1;
                }
                InstKind::StoreDyn(val, base, _) => {
                    inst.kind = InstKind::StoreDynScaled8(*val, *base, shift.idx);
                    stats.folded_stores += 1;
                }
                _ => unreachable!(),
            }
        }
        dead.push(shift.at);
    }

    // Pass 4 — drop the dead shifts, back to front so indices stay
    // valid within each block.
    dead.sort_unstable_by(|a, b| b.cmp(a));
    for (bi, ii) in dead {
        func.blocks[bi].insts.remove(ii);
    }
}

/// One `Shl(idx, 3)` site and the dyn accesses reading its result.
struct Shift {
    at: (usize, usize),
    idx: Operand,
    accesses: Vec<(usize, usize)>,
}

/// Whether `shift.idx` holds the value the shift read at every one of
/// its accesses: a constant or a once-defined value always does (its
/// one def dominates the shift, which dominates the accesses); a
/// re-assigned one only when shift and accesses share a block and no
/// def of the index falls between the shift and the last access.
fn index_unchanged(func: &Function, defs: &HashMap<ValueId, u32>, shift: &Shift) -> bool {
    let Operand::Value(x) = shift.idx else {
        return true;
    };
    if defs[&x] <= 1 {
        return true;
    }
    let (bi, ii) = shift.at;
    if shift.accesses.iter().any(|&(b, i)| b != bi || i <= ii) {
        return false;
    }
    let last = shift
        .accesses
        .iter()
        .map(|&(_, i)| i)
        .max()
        .unwrap_or(ii + 1);
    !func.blocks[bi].insts[ii + 1..last]
        .iter()
        .any(|inst| inst.result == Some(x))
}

/// The value in the byte-offset operand of an 8-byte dyn access.
fn dyn_offset(kind: &InstKind) -> Option<ValueId> {
    match kind {
        InstKind::LoadDyn(_, _, Operand::Value(v))
        | InstKind::StoreDyn(_, _, Operand::Value(v)) => Some(*v),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_core::ssa::{Block, BlockId, Inst, Terminator, Type, ValueInfo};

    fn v(id: u32) -> Operand {
        Operand::Value(ValueId(id))
    }

    fn c(n: i64) -> Operand {
        Operand::ConstI64(n)
    }

    fn def(result: u32, kind: InstKind) -> Inst {
        Inst {
            result: Some(ValueId(result)),
            kind,
            origin: None,
        }
    }

    fn void(kind: InstKind) -> Inst {
        Inst {
            result: None,
            kind,
            origin: None,
        }
    }

    fn shl3(result: u32, idx: u32) -> Inst {
        def(result, InstKind::BinOp(BinOp::Shl, v(idx), c(3)))
    }

    fn add1(result: u32, x: u32) -> Inst {
        def(result, InstKind::BinOp(BinOp::Add, v(x), c(1)))
    }

    /// `%0` base and `%1` index are params; blocks fall through in order.
    fn func(blocks: Vec<Vec<Inst>>) -> Function {
        let n = blocks.len();
        Function {
            name: "f".into(),
            params: vec![ValueId(0), ValueId(1)],
            ret: Type::I64,
            blocks: blocks
                .into_iter()
                .enumerate()
                .map(|(i, insts)| Block {
                    id: BlockId(i as u32),
                    insts,
                    term: if i + 1 < n {
                        Terminator::Br(BlockId(i as u32 + 1))
                    } else {
                        Terminator::Ret(None)
                    },
                })
                .collect(),
            values: (0..8)
                .map(|_| ValueInfo {
                    ty: Type::I64,
                    name: None,
                })
                .collect(),
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        }
    }

    fn run(f: &mut Function) -> (usize, usize) {
        let mut stats = ScaledAddrStats::default();
        fold_function(f, &mut stats);
        (stats.folded_loads, stats.folded_stores)
    }

    fn has_shift(f: &Function) -> bool {
        f.blocks
            .iter()
            .flat_map(|b| &b.insts)
            .any(|i| matches!(i.kind, InstKind::BinOp(BinOp::Shl, ..)))
    }

    #[test]
    fn load_and_store_sharing_one_shift_both_fold() {
        // xs[i] = xs[i] + 1, the store in a later block
        let mut f = func(vec![
            vec![
                shl3(2, 1),
                def(3, InstKind::LoadDyn(Type::I64, v(0), v(2))),
                add1(4, 3),
            ],
            vec![void(InstKind::StoreDyn(v(4), v(0), v(2)))],
        ]);
        assert_eq!(run(&mut f), (1, 1));
        assert!(!has_shift(&f));
        assert_eq!(
            f.blocks[0].insts[0].kind,
            InstKind::LoadDynScaled8(Type::I64, v(0), v(1))
        );
        assert_eq!(
            f.blocks[1].insts[0].kind,
            InstKind::StoreDynScaled8(v(4), v(0), v(1))
        );
    }

    #[test]
    fn shift_also_used_as_an_integer_keeps_every_access() {
        let mut f = func(vec![vec![
            shl3(2, 1),
            def(3, InstKind::LoadDyn(Type::I64, v(0), v(2))),
            void(InstKind::StoreDyn(v(3), v(0), v(2))),
            add1(4, 2),
        ]]);
        assert_eq!(run(&mut f), (0, 0));
        assert!(has_shift(&f));
    }

    #[test]
    fn shift_stored_as_a_value_keeps_its_access() {
        let mut f = func(vec![vec![
            shl3(2, 1),
            void(InstKind::StoreDyn(v(2), v(0), v(2))),
        ]]);
        assert_eq!(run(&mut f), (0, 0));
    }

    #[test]
    fn reassigned_index_between_shift_and_store_keeps_the_shift() {
        // xs[i] = 7 + i++: the slot is taken before i steps
        let mut f = func(vec![vec![
            shl3(2, 1),
            add1(3, 1),
            def(1, InstKind::Copy(Type::I64, v(3))),
            void(InstKind::StoreDyn(c(7), v(0), v(2))),
        ]]);
        assert_eq!(run(&mut f), (0, 0));
        assert!(has_shift(&f));
    }

    #[test]
    fn reassigned_index_after_the_last_access_folds() {
        let mut f = func(vec![vec![
            shl3(2, 1),
            def(3, InstKind::LoadDyn(Type::I64, v(0), v(2))),
            void(InstKind::StoreDyn(v(3), v(0), v(2))),
            add1(4, 1),
            def(1, InstKind::Copy(Type::I64, v(4))),
        ]]);
        assert_eq!(run(&mut f), (1, 1));
        assert!(!has_shift(&f));
    }

    #[test]
    fn reassigned_index_with_an_access_in_another_block_keeps_the_shift() {
        let mut f = func(vec![
            vec![shl3(2, 1), add1(4, 1)],
            vec![
                def(1, InstKind::Copy(Type::I64, v(4))),
                def(3, InstKind::LoadDyn(Type::I64, v(0), v(2))),
            ],
        ]);
        assert_eq!(run(&mut f), (0, 0));
    }
}
