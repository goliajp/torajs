//! Branch fuse — a CondBr whose cond is the block-tail single-use
//! ICmp skips the CSET/CBNZ detour.
//!
//! The unfused shape pays four instructions and a data dependency per
//! branch (`cmp; cset; cbnz; b`): CSET materializes the predicate the
//! CMP already left in NZCV, and CBNZ re-tests it. When the compare
//! is the last instruction of the block and its result feeds only
//! this terminator, the pair fuses to `cmp; b.cond` — and an eq/ne
//! compare against 0 or a null pointer drops the CMP too (`cbz`/`cbnz`
//! on the value register). The block-tail restriction keeps NZCV live
//! across zero intervening instructions; the single-use restriction
//! keeps the (skipped) CSET's 0/1 result unobservable. Every loop
//! header, parity test and nullable-field skip carries this shape.

use torajs_core::ssa::id_hash::HashMap;

use torajs_core::ssa::{
    FPred, Function, IPred, InstKind, Operand, Terminator, Type, ValueId, visit_value_operands,
};

use crate::reg::Reg;

use crate::isa::arm64::bittest;
use crate::isa::arm64::operand::is_f64_zero;
use crate::regalloc::Assignment;

/// One compare picked to emit inside its block's CondBr — integer or
/// float (the mandelbrot decomposition D3: an `FCmp; CondBr` loop
/// exit paid cset+cbnz because only ICmp fused here while the Select
/// path below already took floats).
pub(crate) struct FusedCmp {
    pub pred: FusedSelPred,
    pub lhs: Operand,
    pub rhs: Operand,
    /// `tst lhs, #rhs` stands in for `cmp (lhs & rhs), 0` — a mask
    /// AND absorbed along with the compare. Integer eq / ne only.
    pub test: bool,
    /// The bits a TBZ / TBNZ pair tests in place of `(lhs & rhs) ==/!=
    /// 0`; the AND before the compare is absorbed. See bittest.rs.
    pub bits: Option<[u32; 2]>,
    /// `cmp lhs, w(lhs), sxtw` stands in for `cmp (sext32 lhs), lhs`:
    /// the `shl 32; ashr 32` pair before the compare is absorbed (see
    /// low32.rs), and `lhs` and `rhs` are both x. Integer eq / ne only.
    pub sext: bool,
}

/// Use counts over every inst operand + terminator operand — shared by
/// the CondBr and Select fuse pickers (single-use gates).
pub(crate) fn count_uses(func: &Function) -> Uses {
    let mut uses = Uses(vec![0; func.values.len()]);
    let mut bump = |v: ValueId| {
        let i = v.0 as usize;
        if uses.0.len() <= i {
            uses.0.resize(i + 1, 0);
        }
        uses.0[i] += 1;
    };
    for block in &func.blocks {
        for inst in &block.insts {
            visit_value_operands(&inst.kind, &mut bump);
        }
        match &block.term {
            Terminator::Ret(Some(Operand::Value(v))) => bump(*v),
            Terminator::CondBr {
                cond: Operand::Value(v),
                ..
            } => bump(*v),
            _ => {}
        }
    }
    uses
}

/// By value id, how many operands read it; the fuse pickers ask per
/// instruction, too often for a hash lookup.
pub(crate) struct Uses(Vec<u32>);

impl Uses {
    /// The use count of `v`, `None` when nothing reads it.
    pub(crate) fn get(&self, v: &ValueId) -> Option<&u32> {
        self.0.get(v.0 as usize).filter(|&&n| n > 0)
    }

    pub(crate) fn contains_key(&self, v: &ValueId) -> bool {
        self.get(v).is_some()
    }
}

/// Map of block id → the tail ICmp its CondBr absorbs. The inst-emit
/// loop skips these compares; `emit_fused_condbr` re-emits them fused.
/// `bit_tests` admits the TBZ / TBNZ form (bittest.rs).
pub(crate) fn fusible_cmps(
    func: &Function,
    uses: &Uses,
    bit_tests: bool,
) -> HashMap<u32, FusedCmp> {
    let mut fused = HashMap::default();
    for block in &func.blocks {
        let Terminator::CondBr {
            cond: Operand::Value(v),
            ..
        } = &block.term
        else {
            continue;
        };
        let Some(tail) = block.insts.last() else {
            continue;
        };
        if tail.result != Some(*v) || uses.get(v) != Some(&1) {
            continue;
        }
        let pred = match &tail.kind {
            InstKind::ICmp(pred, _, _) => FusedSelPred::Int(*pred),
            // `FPred::One` never fuses: ordered != has no single cond
            // code (`fpred_to_cond` rejects it) — it keeps the 3-inst
            // CSET MI / CSET GT / ORR path in emit_fcmp.
            InstKind::FCmp(pred, _, _) if *pred != FPred::One => FusedSelPred::Float(*pred),
            _ => continue,
        };
        let (InstKind::ICmp(_, lhs, rhs) | InstKind::FCmp(_, lhs, rhs)) = &tail.kind else {
            unreachable!("arm above admits only compares");
        };
        let sext = match pred {
            FusedSelPred::Int(IPred::Eq | IPred::Ne) => {
                super::low32::sext_compare(&block.insts, uses)
            }
            _ => None,
        };
        let bit_test = match pred {
            FusedSelPred::Int(p) if bit_tests && sext.is_none() => {
                bittest::pick(block, p, lhs, rhs, uses)
            }
            _ => None,
        };
        let (lhs, rhs, bits) = match (sext, bit_test) {
            (Some(x), _) => (x, x, None),
            (None, Some((x, bits))) => (x, *rhs, Some(bits)),
            (None, None) => (*lhs, *rhs, None),
        };
        fused.insert(
            block.id.0,
            FusedCmp {
                pred,
                lhs,
                rhs,
                test: false,
                bits,
                sext: sext.is_some(),
            },
        );
    }
    fused
}

/// A fused compare's predicate — integer or float. Shared by the
/// CondBr fuse (`FusedCmp`) and the Select fuse (`FusedSelCmp`); the
/// CSINC fuse only ever constructs the Int arm.
#[derive(Clone, Copy)]
pub(crate) enum FusedSelPred {
    Int(IPred),
    Float(FPred),
}

pub(crate) struct FusedSelCmp {
    pub pred: FusedSelPred,
    pub lhs: Operand,
    pub rhs: Operand,
}

/// Map of `(block id, cmp inst index)` → the compare absorbed by the
/// Select immediately after it. Same NZCV story as the CondBr fuse:
/// the compare re-emits right before the CSEL (zero intervening
/// instructions), and the single-use gate keeps the skipped CSET's
/// 0/1 result unobservable. Collatz's outer max-update select and
/// every blade-2 formed `icmp; select` pair carry this shape; the
/// parity selects share their cond (use count 2) and keep the
/// cset + cmp #0 path.
///
/// An FCmp cond fuses under two extra gates:
///   - `FPred::One` never fuses — ordered ≠ is a 3-inst
///     CSET MI / CSET GT / ORR sequence with no single cond code
///     (`fpred_to_cond` rejects it).
///   - When the Select's value type is F64, both compare operands
///     must sit in allocated FPRs (`Reg::Fpr`, never V16-V18 — the
///     allocator reserves those out of the pool). The FPR value arms
///     occupy FP_SCRATCH_LHS/RHS, so a compare operand that needed an
///     FPR materialize would clobber a value arm before the FCSEL
///     reads it. Non-F64 selects need no gate: their value arms ride
///     GPR scratches, a different register file.
pub(crate) fn fusible_select_cmps(
    func: &Function,
    uses: &Uses,
    alloc: &Assignment,
) -> HashMap<(u32, u32), FusedSelCmp> {
    let mut fused = HashMap::default();
    for block in &func.blocks {
        for (ii, pair) in block.insts.windows(2).enumerate() {
            let InstKind::Select(sel_ty, Operand::Value(c), _, _) = &pair[1].kind else {
                continue;
            };
            if pair[0].result != Some(*c) || uses.get(c) != Some(&1) {
                continue;
            }
            let (pred, lhs, rhs) = match &pair[0].kind {
                InstKind::ICmp(pred, lhs, rhs) => (FusedSelPred::Int(*pred), lhs, rhs),
                InstKind::FCmp(pred, lhs, rhs) => {
                    if *pred == FPred::One {
                        continue;
                    }
                    if *sel_ty == Type::F64 {
                        let in_fpr = |op: &Operand| {
                            matches!(op, Operand::Value(v)
                                if matches!(alloc.of(*v), Reg::Fpr(_)))
                        };
                        if !(in_fpr(lhs) && (in_fpr(rhs) || is_f64_zero(rhs))) {
                            continue;
                        }
                    }
                    (FusedSelPred::Float(*pred), lhs, rhs)
                }
                _ => continue,
            };
            fused.insert(
                (block.id.0, ii as u32),
                FusedSelCmp {
                    pred,
                    lhs: *lhs,
                    rhs: *rhs,
                },
            );
        }
    }
    fused
}

/// Predicate inversion for the layout-driven branch flip: when the
/// then-target is the fall-through block, `cmp; b.<pred> then; b
/// else` becomes `cmp; b.<!pred> else` and the hot successor runs on
/// the not-taken path. Exact for integer predicates (no NaN cases).
pub(crate) fn invert_ipred(pred: IPred) -> IPred {
    match pred {
        IPred::Eq => IPred::Ne,
        IPred::Ne => IPred::Eq,
        IPred::Slt => IPred::Sge,
        IPred::Sge => IPred::Slt,
        IPred::Sgt => IPred::Sle,
        IPred::Sle => IPred::Sgt,
        IPred::Ult => IPred::Uge,
        IPred::Uge => IPred::Ult,
    }
}

#[cfg(test)]
mod tests {
    use super::super::compile_function;
    use super::*;
    use crate::isa::Arm64;
    use torajs_core::ssa::{Block, BlockId, Inst, Type, ValueInfo};

    /// b0: %0 = zext(true); %1 = icmp(pred, %0, rhs); CondBr(%1, b1, b2)
    /// b1/b2: materialize + ret. `extra_use` adds a second consumer of
    /// the icmp result in b1 (kills the fuse).
    fn icmp_condbr_func(pred: IPred, rhs: Operand, extra_use: bool) -> Function {
        let vi = |n: &str| ValueInfo {
            ty: Type::I64,
            name: Some(n.into()),
        };
        let mk = |result: u32, kind: InstKind| Inst {
            result: Some(ValueId(result)),
            kind,
            origin: None,
        };
        let b1_insts = if extra_use {
            vec![mk(2, InstKind::ZExtBoolToI64(Operand::Value(ValueId(1))))]
        } else {
            vec![mk(2, InstKind::ZExtBoolToI64(Operand::ConstBool(true)))]
        };
        Function {
            name: "f".into(),
            params: vec![],
            ret: Type::I64,
            values: vec![vi("v0"), vi("v1"), vi("v2"), vi("v3")],
            blocks: vec![
                Block {
                    id: BlockId(0),
                    insts: vec![
                        mk(0, InstKind::ZExtBoolToI64(Operand::ConstBool(true))),
                        mk(1, InstKind::ICmp(pred, Operand::Value(ValueId(0)), rhs)),
                    ],
                    term: Terminator::CondBr {
                        cond: Operand::Value(ValueId(1)),
                        then_blk: BlockId(1),
                        else_blk: BlockId(2),
                    },
                },
                Block {
                    id: BlockId(1),
                    insts: b1_insts,
                    term: Terminator::Ret(Some(Operand::Value(ValueId(2)))),
                },
                Block {
                    id: BlockId(2),
                    insts: vec![mk(3, InstKind::ZExtBoolToI64(Operand::ConstBool(false)))],
                    term: Terminator::Ret(Some(Operand::Value(ValueId(3)))),
                },
            ],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        }
    }

    fn words_of(bytes: &[u8]) -> Vec<u32> {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect()
    }

    fn is_cset(w: u32) -> bool {
        (w & 0xFFFF_0FE0) == 0x9A9F_07E0
    }

    #[test]
    fn tail_single_use_icmp_fuses() {
        let func = icmp_condbr_func(IPred::Sgt, Operand::ConstI64(5), false);
        let fused = fusible_cmps(&func, &count_uses(&func), true);
        assert_eq!(fused.len(), 1);
        assert!(fused.contains_key(&0));
        let words = words_of(&compile_function::<Arm64>(&func).bytes);
        assert!(!words.iter().any(|w| is_cset(*w)), "cset must be gone");
        assert_eq!(
            words.iter().filter(|w| (*w >> 24) == 0x54).count(),
            1,
            "one b.cond"
        );
    }

    /// b0: %0 = sitofp(3); %1 = fcmp(pred, %0, 4.0); CondBr(%1, b1, b2).
    fn fcmp_condbr_func(pred: torajs_core::ssa::FPred) -> Function {
        let mk = |result: u32, kind: InstKind| Inst {
            result: Some(ValueId(result)),
            kind,
            origin: None,
        };
        let vi = |ty: Type, n: &str| ValueInfo {
            ty,
            name: Some(n.into()),
        };
        Function {
            name: "f".into(),
            params: vec![],
            ret: Type::I64,
            values: vec![
                vi(Type::F64, "v0"),
                vi(Type::Bool, "v1"),
                vi(Type::I64, "v2"),
                vi(Type::I64, "v3"),
            ],
            blocks: vec![
                Block {
                    id: BlockId(0),
                    insts: vec![
                        mk(0, InstKind::SiToFp(Operand::ConstI64(3))),
                        mk(
                            1,
                            InstKind::FCmp(
                                pred,
                                Operand::Value(ValueId(0)),
                                Operand::ConstF64(4.0),
                            ),
                        ),
                    ],
                    term: Terminator::CondBr {
                        cond: Operand::Value(ValueId(1)),
                        then_blk: BlockId(1),
                        else_blk: BlockId(2),
                    },
                },
                Block {
                    id: BlockId(1),
                    insts: vec![mk(2, InstKind::ZExtBoolToI64(Operand::ConstBool(true)))],
                    term: Terminator::Ret(Some(Operand::Value(ValueId(2)))),
                },
                Block {
                    id: BlockId(2),
                    insts: vec![mk(3, InstKind::ZExtBoolToI64(Operand::ConstBool(false)))],
                    term: Terminator::Ret(Some(Operand::Value(ValueId(3)))),
                },
            ],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        }
    }

    #[test]
    fn tail_single_use_fcmp_fuses() {
        let func = fcmp_condbr_func(torajs_core::ssa::FPred::Ogt);
        let fused = fusible_cmps(&func, &count_uses(&func), true);
        assert_eq!(fused.len(), 1, "FCmp CondBr must fuse (mandelbrot D3)");
        let words = words_of(&compile_function::<Arm64>(&func).bytes);
        assert!(!words.iter().any(|w| is_cset(*w)), "cset must be gone");
        assert_eq!(
            words.iter().filter(|w| (*w >> 24) == 0x54).count(),
            1,
            "one b.cond"
        );
    }

    #[test]
    fn fcmp_one_keeps_the_cset_form() {
        // Ordered != has no single cond code — never fuses.
        let func = fcmp_condbr_func(torajs_core::ssa::FPred::One);
        assert!(fusible_cmps(&func, &count_uses(&func), true).is_empty());
    }

    #[test]
    fn second_use_keeps_the_cset_form() {
        let func = icmp_condbr_func(IPred::Sgt, Operand::ConstI64(5), true);
        assert!(fusible_cmps(&func, &count_uses(&func), true).is_empty());
        let words = words_of(&compile_function::<Arm64>(&func).bytes);
        assert!(words.iter().any(|w| is_cset(*w)), "cset must remain");
    }

    #[test]
    fn eq_zero_fuses_to_cbz_without_cmp() {
        let func = icmp_condbr_func(IPred::Eq, Operand::ConstI64(0), false);
        assert_eq!(fusible_cmps(&func, &count_uses(&func), true).len(), 1);
        let words = words_of(&compile_function::<Arm64>(&func).bytes);
        assert!(!words.iter().any(|w| is_cset(*w)));
        // no CMP-immediate either — the value branches directly. The
        // then-target is the fall-through block, so the layout flip
        // inverts eq → ne and the CBZ emits as CBNZ to the else.
        assert!(words.iter().any(|w| (*w >> 24) == 0xB5), "cbnz present");
        assert!(
            !words.iter().any(|w| (*w >> 24) == 0x54),
            "no b.cond needed"
        );
    }

    #[test]
    fn zero_uge_value_fuses_to_cbz_without_cmp() {
        let mut func = icmp_condbr_func(IPred::Uge, Operand::ConstI64(0), false);
        func.blocks[0].insts[1].kind =
            InstKind::ICmp(IPred::Uge, Operand::ConstI64(0), Operand::Value(ValueId(0)));
        assert_eq!(fusible_cmps(&func, &count_uses(&func), true).len(), 1);
        let words = words_of(&compile_function::<Arm64>(&func).bytes);
        // `0 >=u v` is `v == 0`; the then-target falls through, so the
        // flipped `0 <u v` branches to the else with CBNZ
        assert!(words.iter().any(|w| (*w >> 24) == 0xB5), "cbnz present");
        assert!(!words.iter().any(|w| (*w >> 24) == 0x54), "no b.cond");
        assert!(!words.iter().any(|w| (*w & 0xFF00_001F) == 0xEB00_001F));
    }

    #[test]
    fn eq_i32_zero_fuses_to_the_w_form_cbz() {
        let func = icmp_condbr_func(IPred::Eq, Operand::ConstI32(0), false);
        let words = words_of(&compile_function::<Arm64>(&func).bytes);
        // an I32 value's high half is not canonical: CBNZ Wt, not Xt,
        // and no W-form CMP against a materialized zero
        assert!(words.iter().any(|w| (*w >> 24) == 0x35), "cbnz w present");
        assert!(!words.iter().any(|w| (*w >> 24) == 0xB5), "no x-form cbnz");
        assert!(!words.iter().any(|w| (*w & 0xFFE0_FC1F) == 0x6B00_001F));
    }

    #[test]
    fn eq_null_ptr_fuses_to_the_x_form_cbz() {
        let func = icmp_condbr_func(IPred::Eq, Operand::ConstPtrNull, false);
        let words = words_of(&compile_function::<Arm64>(&func).bytes);
        assert!(words.iter().any(|w| (*w >> 24) == 0xB5), "cbnz x present");
        assert!(!words.iter().any(|w| (*w >> 24) == 0x54), "no b.cond");
        // no CMP, register or immediate form
        assert!(!words.iter().any(|w| (*w & 0xFF00_001F) == 0xEB00_001F));
        assert!(!words.iter().any(|w| (*w & 0xFF00_001F) == 0xF100_001F));
    }

    #[test]
    fn br_to_next_block_elides() {
        // b0: [inst] br b1 ; b1: ret — the B is a fall-through.
        let vi = ValueInfo {
            ty: Type::I64,
            name: Some("v".into()),
        };
        let func = Function {
            name: "f".into(),
            params: vec![],
            ret: Type::I64,
            values: vec![vi],
            blocks: vec![
                Block {
                    id: BlockId(0),
                    insts: vec![Inst {
                        result: Some(ValueId(0)),
                        kind: InstKind::ZExtBoolToI64(Operand::ConstBool(true)),
                        origin: None,
                    }],
                    term: Terminator::Br(BlockId(1)),
                },
                Block {
                    id: BlockId(1),
                    insts: vec![],
                    term: Terminator::Ret(Some(Operand::Value(ValueId(0)))),
                },
            ],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        };
        let words = words_of(&compile_function::<Arm64>(&func).bytes);
        assert!(
            !words.iter().any(|w| (*w >> 26) == 0b000101),
            "unconditional B must be elided"
        );
    }
}
