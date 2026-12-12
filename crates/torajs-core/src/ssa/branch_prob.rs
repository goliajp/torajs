//! Cold-arm prediction — the part of Ball & Larus (PLDI 1993,
//! "Branch Prediction for Free") this compiler can decide
//! mechanically. Feeds [`super::block_freq`].
//!
//! A conditional has a cold arm when the first matching rule says so:
//!
//! 1. **Throw probe** — `icmp ne (load (global_ref THROW_ACTIVE)), 0`:
//!    the throw arm is taken only when an exception is in flight.
//! 2. **Unreachable arm** — an arm ending in `unreachable`, or one that
//!    raises an error: it ends in a branch on the throw probe whose
//!    nothing-thrown side is `unreachable` (the nullish check in front
//!    of a property read).
//! 3. **Header flag guard** — `icmp eq|ne (and (load p +off), MASK), K`
//!    with `off` inside the refcount-and-flags word and `K` a constant,
//!    where exactly one arm calls something: the latin1 / frozen / COW
//!    bit tests and the array element-kind test guarding a runtime slow
//!    path. When neither arm calls, an arm that only tests again in
//!    front of a call is the cold one: the `any[]` read's dense test,
//!    whose other arm tries the slot-hole cell before the call. A test
//!    of the type tag alone is not read this way: the arm that tests
//!    again narrows the kind (a struct, then which class) and is the
//!    common one. Object fields start past the 32-byte header, so a
//!    user's `(o.flags & 4) !== 0` never reads as one; nor does a load of a
//!    typed stack slot (`alloca`), which also sits at offset 0.
//! 4. **Length guard** — the out-of-bounds arm of an unsigned compare
//!    against the array length word (`bounds`).
//! 5. **Boxed-value guard** — a compare of `ptrtoint v` (the null test
//!    of a pointer the lowerer loaded) or of its tag bits (`and` with a
//!    mask, `lshr 48`) with a constant, or an `and` / `or` of such
//!    compares, where exactly one arm calls something: is-string /
//!    is-number / both-int tests in front of the generic kernel.
//!    `ptrtoint` comes only from the lowerer: no source construct
//!    exposes a NaN-box's bits.
//! 6. **Int pair test** — an `and` of two compares of a boxed value's
//!    tag (`lshr (ptrtoint v), 48`) with a constant: the test the
//!    lowerer puts in front of arithmetic on two `any` operands, whose
//!    then arm is the int fast path (the small-integer speculation of
//!    every JS engine). The else arm, the generic number / string path,
//!    is cold even though neither arm calls: when it is the one that
//!    runs, its float temporaries cost spill traffic, never a call.
//!    Not when an operand is a call's answer: the generic kernels box
//!    a double whenever an input was not an int (`+s` on a numeric
//!    string), so the else arm is the one that runs.
//! 7. **Hole test** — the null arm of a pointer slot load that only
//!    spells `undefined` (`hole`).
//! 8. **Prototype slot probe** — `icmp eq|ne (ptrtoint (load
//!    (global_ref BUILTIN_PROTO_SLOTS) +off)), 0`: the slot holds a
//!    builtin's prototype once something forced the mint (a read of
//!    `X.prototype`, a patch of it, a dispatch miss) and 0 until then,
//!    so the minted arm, which goes on to read the prototype before
//!    deciding on the walk, is the one a program that never reaches
//!    for the prototype never takes (the `in` operator's check past the
//!    own face of a plain object literal).
//! 9. **Class-touched probe** — the raised arm of a class's slot in the
//!    class-touched table, raised once a user write reached a class
//!    prototype (`class_touched`).
//!
//! Every other branch predicts nothing, and nothing splits on it: the
//! lowerer emits many conditionals no rule reads (loop versioning on a
//! combination of header bits, fused guards), and splitting those
//! evenly halves the estimate for whichever copy actually runs.
//!
//! Two classic heuristics are deliberately absent. The call heuristic
//! ("an arm that calls is rarely taken") misreads user code such as
//! `if (q.length > 16) q.shift()`, taken on almost every iteration;
//! it applies here only through rules 3–5, where the compare is one
//! the lowerer itself emitted. The opcode heuristic ("equality is
//! usually false") lost 14% on collatz's `n % 2 === 0` when block
//! layout tried it.
//!
//! A guard arm predicted cold but actually hot costs a store and a
//! reload around a call that itself costs far more.

use std::cell::OnceCell;

use crate::ssa::{
    BinOp, BlockId, Function, GlobalTarget, IPred, InstKind, Operand, RuntimeStatic, Terminator,
    ValueId,
};

mod bounds;
mod class_touched;
mod defs;
mod hole;
use bounds::{length_cells, out_of_bounds_arm};
use class_touched::is_class_touched_probe;
use defs::{Defs, single_defs, value_def};
use hole::hole_arm;

/// Odds of an arm that runs only when an exception is in flight or
/// the program is about to trap.
pub const P_NEVER: f64 = 1.0 / 1024.0;
/// Odds of a runtime slow path whose trigger is data the program
/// controls (a non-latin1 string, a frozen array, a grow).
pub const P_SLOW_PATH: f64 = 1.0 / 64.0;

/// Every predicted-cold edge: the branching block, the arm it rarely
/// takes, and the odds of taking it.
pub fn cold_arms(func: &Function) -> Vec<(BlockId, BlockId, f64)> {
    if !(func.blocks.iter()).any(|b| matches!(b.term, Terminator::CondBr { .. })) {
        return Vec::new();
    }
    let defs = single_defs(func);
    // only a bounds check asks, and most functions have none
    let cells = OnceCell::new();
    let in_cell = |v: ValueId| {
        let cells = cells.get_or_init(|| length_cells(func, &defs));
        cells.get(v.0 as usize) == Some(&true)
    };
    let arms = Arms {
        func,
        blocks: positions(func),
        defs: &defs,
    };
    let (calls, ends_unreachable, throws) = (
        |b| arms.calls(b),
        |b| arms.ends_unreachable(b),
        |b| arms.throws(b),
    );

    let mut out = Vec::new();
    for b in &func.blocks {
        let Terminator::CondBr {
            cond,
            then_blk,
            else_blk,
        } = &b.term
        else {
            continue;
        };
        let (t, e) = (*then_blk, *else_blk);
        if t == e {
            continue;
        }
        let cond = value_def(cond, &defs);
        let calling_arm = || if calls(t) { t } else { e };
        // scans both arms: asked last
        let one_calls = || calls(t) != calls(e);
        let arm = if cond.is_some_and(|c| is_throw_probe(c, &defs)) {
            Some((t, P_NEVER))
        } else if ends_unreachable(t) != ends_unreachable(e) {
            Some((if ends_unreachable(t) { t } else { e }, P_NEVER))
        } else if throws(t) != throws(e) {
            Some((if throws(t) { t } else { e }, P_NEVER))
        } else if cond.is_some_and(|c| is_flag_guard(c, &defs)) && one_calls() {
            Some((calling_arm(), P_SLOW_PATH))
        } else if let Some(g) = cond
            .filter(|c| is_flag_guard(c, &defs) && !is_kind_test(c, &defs))
            .and_then(|_| arms.guard_arm(t, e))
        {
            Some((g, P_SLOW_PATH))
        } else if let Some(oob) = cond.and_then(|c| out_of_bounds_arm(c, &defs, &in_cell, t, e)) {
            Some((oob, P_SLOW_PATH))
        } else if let Some(minted) = cond.and_then(|c| minted_arm(c, &defs, t, e)) {
            Some((minted, P_SLOW_PATH))
        } else if cond.is_some_and(|c| is_class_touched_probe(c, &defs)) {
            Some((t, P_SLOW_PATH))
        } else if cond.is_some_and(|c| is_boxed_guard(c, &defs, 1)) && one_calls() {
            Some((calling_arm(), P_SLOW_PATH))
        } else if cond.is_some_and(|c| is_int_pair_test(c, &defs)) {
            Some((e, P_SLOW_PATH))
        } else {
            cond.and_then(|c| hole_arm(func, &arms.blocks, c, &defs, t, e))
                .map(|hole| (hole, P_SLOW_PATH))
        };
        if let Some((cold, p)) = arm {
            out.push((b.id, cold, p));
        }
    }
    out
}

/// What the cold-arm rules ask of a branch's target block.
struct Arms<'f, 'd> {
    func: &'f Function,
    /// Each block's position, by id.
    blocks: Vec<usize>,
    defs: &'d Defs<'f>,
}

impl Arms<'_, '_> {
    fn term(&self, b: BlockId) -> &Terminator {
        &self.func.blocks[self.blocks[b.0 as usize]].term
    }

    fn calls(&self, b: BlockId) -> bool {
        self.func.blocks[self.blocks[b.0 as usize]]
            .insts
            .iter()
            .any(|i| {
                matches!(
                    i.kind,
                    InstKind::Call(..) | InstKind::CallIndirect(..) | InstKind::RcDecAny(_)
                )
            })
    }

    /// The arm of a header flag guard neither arm of which calls that
    /// only tests again in front of a call: no call or store of its own,
    /// and a branch exactly one arm of which calls (an `any[]` read's
    /// slot-hole arm, behind the dense test).
    fn guard_arm(&self, t: BlockId, e: BlockId) -> Option<BlockId> {
        let guards = |b: BlockId| {
            let block = &self.func.blocks[self.blocks[b.0 as usize]];
            let pure = block.insts.iter().all(|i| {
                !matches!(
                    i.kind,
                    InstKind::Call(..)
                        | InstKind::CallIndirect(..)
                        | InstKind::RcDecAny(_)
                        | InstKind::Store(..)
                )
            });
            match block.term {
                Terminator::CondBr {
                    then_blk, else_blk, ..
                } => pure && self.calls(then_blk) != self.calls(else_blk),
                _ => false,
            }
        };
        if self.calls(t) || self.calls(e) {
            return None;
        }
        match (guards(t), guards(e)) {
            (true, false) => Some(t),
            (false, true) => Some(e),
            _ => None,
        }
    }

    fn ends_unreachable(&self, b: BlockId) -> bool {
        matches!(self.term(b), Terminator::Unreachable)
    }

    /// A block that raises an error: its branch on the throw probe goes
    /// on only into `unreachable` when nothing was thrown.
    fn throws(&self, b: BlockId) -> bool {
        match self.term(b) {
            Terminator::CondBr { cond, else_blk, .. } => {
                self.ends_unreachable(*else_blk)
                    && value_def(cond, self.defs).is_some_and(|c| is_throw_probe(c, self.defs))
            }
            _ => false,
        }
    }
}

/// Each block's position, by id.
fn positions(func: &Function) -> Vec<usize> {
    let span = (func.blocks.iter()).map(|b| b.id.0 as usize + 1).max();
    let mut blocks = vec![usize::MAX; span.unwrap_or(0)];
    for (i, b) in func.blocks.iter().enumerate() {
        blocks[b.id.0 as usize] = i;
    }
    blocks
}

fn is_zero(op: &Operand) -> bool {
    matches!(op, Operand::ConstI64(0))
}

/// `icmp ne (load (global_ref THROW_ACTIVE)), 0`.
fn is_throw_probe(cond: &InstKind, defs: &Defs) -> bool {
    let InstKind::ICmp(IPred::Ne, flag, zero) = cond else {
        return false;
    };
    if !is_zero(zero) {
        return false;
    }
    let Some(InstKind::Load(_, addr, 0)) = value_def(flag, defs) else {
        return false;
    };
    matches!(
        value_def(addr, defs),
        Some(InstKind::GlobalRef(GlobalTarget::Runtime(
            RuntimeStatic::ThrowActive
        )))
    )
}

/// Bytes of the refcount-and-flags word at the head of every heap cell.
const FLAGS_WORD_BYTES: u64 = 8;

/// The type tag's bits in the refcount-and-flags word.
const TYPE_TAG_BITS: u64 = 0xFFFF << (8 * std::mem::offset_of!(torajs_abi::HeapHeader, type_tag));

/// A constant: an immediate, or the value `iconst_hoist` minted for one.
fn is_const(op: &Operand, defs: &Defs) -> bool {
    matches!(op, Operand::ConstI64(_))
        || matches!(
            value_def(op, defs),
            Some(InstKind::Copy(_, Operand::ConstI64(_)))
        )
}

/// `icmp eq|ne (and (load p +off), MASK), K` — a test of header bits —
/// or `icmp eq|ne (xor (and (load p +off), MASK), C), K`, the same test
/// with its constant folded into a register cell.
fn is_flag_guard(cond: &InstKind, defs: &Defs) -> bool {
    let InstKind::ICmp(IPred::Ne | IPred::Eq, masked, k) = cond else {
        return false;
    };
    // a guard on the 32-bit flags half (a field store's frozen / exotic
    // test) spells its mask and constant as i32
    if !is_const(k, defs) && !matches!(k, Operand::ConstI32(_)) {
        return false;
    }
    let masked = match value_def(masked, defs) {
        Some(InstKind::BinOp(BinOp::Xor, m, Operand::ConstI64(_))) => m,
        _ => masked,
    };
    let Some(InstKind::BinOp(BinOp::And, word, Operand::ConstI64(_) | Operand::ConstI32(_))) =
        value_def(masked, defs)
    else {
        return false;
    };
    let Some(InstKind::Load(_, p, off)) = value_def(word, defs) else {
        return false;
    };
    // a typed slot mem2reg left in place also loads at offset 0; an
    // `alloca_bytes` may be a stack-promoted cell with a real header
    *off < FLAGS_WORD_BYTES && !matches!(value_def(p, defs), Some(InstKind::Alloca(_)))
}

/// A header test whose mask is the type tag alone: it asks what kind
/// of cell this is, and a kind is no slow-path bit.
fn is_kind_test(cond: &InstKind, defs: &Defs) -> bool {
    let InstKind::ICmp(_, masked, _) = cond else {
        return false;
    };
    let Some(InstKind::BinOp(BinOp::And, word, mask)) = value_def(masked, defs) else {
        return false;
    };
    let mask = match mask {
        Operand::ConstI64(m) => *m as u64,
        Operand::ConstI32(m) => u64::from(*m as u32),
        _ => return false,
    };
    let Some(InstKind::Load(_, _, off)) = value_def(word, defs) else {
        return false;
    };
    // a wider mask (the 64-bit read at +4 that also tests the class
    // tag) must not lose its high bits to the shift
    let s = 8 * *off;
    *off < FLAGS_WORD_BYTES && (mask << s) >> s == mask && mask << s == TYPE_TAG_BITS
}

/// A compare of `ptrtoint v`, or of its tag bits, with a constant; or
/// an `and` / `or` of two such compares (`depth` bounds the nesting).
fn is_boxed_guard(cond: &InstKind, defs: &Defs, depth: u32) -> bool {
    let is_bits = |op: &Operand| matches!(value_def(op, defs), Some(InstKind::PtrToInt(_)));
    match cond {
        InstKind::ICmp(IPred::Eq | IPred::Ne, x, k) if is_const(k, defs) => {
            is_bits(x)
                || matches!(
                    value_def(x, defs),
                    Some(InstKind::BinOp(BinOp::And | BinOp::LShr, w, Operand::ConstI64(_)))
                        if is_bits(w)
                )
        }
        InstKind::BinOp(BinOp::And | BinOp::Or, a, b) if depth > 0 => [a, b]
            .iter()
            .all(|op| value_def(op, defs).is_some_and(|c| is_boxed_guard(c, defs, depth - 1))),
        _ => false,
    }
}

/// The arm a prototype slot probe takes once the prototype is minted:
/// `cond` is `icmp eq|ne (ptrtoint (load (global_ref
/// BUILTIN_PROTO_SLOTS) +off)), 0`, the `ne` side.
fn minted_arm(cond: &InstKind, defs: &Defs, t: BlockId, e: BlockId) -> Option<BlockId> {
    let InstKind::ICmp(pred @ (IPred::Eq | IPred::Ne), bits, zero) = cond else {
        return None;
    };
    if !is_zero(zero) {
        return None;
    }
    let Some(InstKind::PtrToInt(slot)) = value_def(bits, defs) else {
        return None;
    };
    let Some(InstKind::Load(_, slots, _)) = value_def(slot, defs) else {
        return None;
    };
    let probe = matches!(
        value_def(slots, defs),
        Some(InstKind::GlobalRef(GlobalTarget::Runtime(
            RuntimeStatic::BuiltinProtoSlots
        )))
    );
    probe.then(|| if *pred == IPred::Ne { t } else { e })
}

/// `and (icmp eq (lshr (ptrtoint a), 48), K), (icmp eq (lshr (ptrtoint b), 48), K)`.
fn is_int_pair_test(cond: &InstKind, defs: &Defs) -> bool {
    let not_a_call_answer = |w: &Operand| match value_def(w, defs) {
        Some(InstKind::PtrToInt(v)) => !matches!(
            value_def(v, defs),
            Some(InstKind::Call(..) | InstKind::CallIndirect(..))
        ),
        _ => false,
    };
    let tag = |op: &Operand| match value_def(op, defs) {
        Some(InstKind::ICmp(IPred::Eq, x, k)) if is_const(k, defs) => matches!(
            value_def(x, defs),
            Some(InstKind::BinOp(BinOp::LShr, w, Operand::ConstI64(48))) if not_a_call_answer(w)
        ),
        _ => false,
    };
    matches!(cond, InstKind::BinOp(BinOp::And, a, b) if tag(a) && tag(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssa::{Block, FuncId, Inst, Type, ValueId};

    fn func(blocks: Vec<Block>) -> Function {
        Function {
            name: "test".into(),
            params: vec![],
            ret: Type::Void,
            blocks,
            values: vec![],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        }
    }

    fn block(id: u32, insts: Vec<Inst>, term: Terminator) -> Block {
        Block {
            id: BlockId(id),
            insts,
            term,
        }
    }

    fn inst(result: u32, kind: InstKind) -> Inst {
        Inst {
            result: Some(ValueId(result)),
            kind,
            origin: None,
        }
    }

    fn call() -> Inst {
        Inst {
            result: None,
            kind: InstKind::call(crate::ssa::CallTarget::post_settle(FuncId(0)), vec![]),
            origin: None,
        }
    }

    fn v(id: u32) -> Operand {
        Operand::Value(ValueId(id))
    }

    fn cond_br(cond: u32, then_blk: u32, else_blk: u32) -> Terminator {
        Terminator::CondBr {
            cond: v(cond),
            then_blk: BlockId(then_blk),
            else_blk: BlockId(else_blk),
        }
    }

    /// A field store's frozen / exotic test reads the 32-bit flags half
    /// and spells its mask and constant as i32.
    #[test]
    fn an_i32_flag_guard_predicts_its_calling_arm_cold() {
        let guard = vec![
            inst(1, InstKind::Load(Type::I32, v(0), 4)),
            inst(
                2,
                InstKind::BinOp(BinOp::And, v(1), Operand::ConstI32(-2146435072)),
            ),
            inst(3, InstKind::ICmp(IPred::Ne, v(2), Operand::ConstI32(0))),
        ];
        let f = func(vec![
            block(0, guard, cond_br(3, 2, 1)),
            block(1, vec![], Terminator::Br(BlockId(3))),
            block(2, vec![call()], Terminator::Br(BlockId(3))),
            block(3, vec![], Terminator::Ret(None)),
        ]);
        assert_eq!(cold_arms(&f), vec![(BlockId(0), BlockId(2), P_SLOW_PATH)]);
    }

    /// An `any[]` read's dense test: neither arm calls, the slot-hole
    /// arm tests again in front of the call and is the cold one.
    #[test]
    fn a_flag_guard_arm_that_tests_again_before_a_call_is_cold() {
        let dense = vec![
            inst(1, InstKind::Load(Type::I64, v(0), 0)),
            inst(
                2,
                InstKind::BinOp(BinOp::And, v(1), Operand::ConstI64(0x8448 << 48)),
            ),
            inst(
                3,
                InstKind::ICmp(IPred::Eq, v(2), Operand::ConstI64(8 << 48)),
            ),
        ];
        let holey = vec![
            inst(
                4,
                InstKind::BinOp(BinOp::And, v(2), Operand::ConstI64(!(0x400 << 48))),
            ),
            inst(
                5,
                InstKind::ICmp(IPred::Eq, v(4), Operand::ConstI64(8 << 48)),
            ),
        ];
        let f = |slow: Vec<Inst>| {
            func(vec![
                block(0, dense.clone(), cond_br(3, 1, 2)),
                block(1, vec![], Terminator::Br(BlockId(4))),
                block(2, holey.clone(), cond_br(5, 1, 3)),
                block(3, slow, Terminator::Br(BlockId(4))),
                block(4, vec![], Terminator::Ret(None)),
            ])
        };
        assert_eq!(
            cold_arms(&f(vec![call()])),
            vec![(BlockId(0), BlockId(2), P_SLOW_PATH)]
        );
        assert_eq!(cold_arms(&f(vec![])), vec![]);
    }

    /// A drop's test of the type tag: neither arm calls, the struct arm
    /// tests the class tag before falling through and is the common one.
    #[test]
    fn a_kind_test_arm_that_tests_again_before_a_call_predicts_nothing() {
        let test = |mask: i32, pred, k: i32| {
            vec![
                inst(1, InstKind::Load(Type::I32, v(0), 4)),
                inst(
                    2,
                    InstKind::BinOp(BinOp::And, v(1), Operand::ConstI32(mask)),
                ),
                inst(3, InstKind::ICmp(pred, v(2), Operand::ConstI32(k))),
            ]
        };
        let f = |head: Vec<Inst>| {
            func(vec![
                block(0, head, cond_br(3, 1, 2)),
                block(
                    1,
                    vec![
                        inst(4, InstKind::Load(Type::I32, v(0), 8)),
                        inst(5, InstKind::ICmp(IPred::Eq, v(4), Operand::ConstI32(38))),
                    ],
                    cond_br(5, 3, 5),
                ),
                block(
                    2,
                    vec![
                        inst(
                            6,
                            InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::UndefCell)),
                        ),
                        inst(7, InstKind::ICmp(IPred::Eq, v(0), v(6))),
                    ],
                    cond_br(7, 4, 5),
                ),
                block(3, vec![], Terminator::Ret(None)),
                block(4, vec![call()], Terminator::Ret(None)),
                block(5, vec![call()], Terminator::Ret(None)),
            ])
        };
        assert_eq!(cold_arms(&f(test(0xFFFF, IPred::Eq, 1))), vec![]);
        assert_eq!(
            cold_arms(&f(test(-2146435072, IPred::Ne, 0))),
            vec![(BlockId(0), BlockId(1), P_SLOW_PATH)]
        );
        let type_and_class = vec![
            inst(1, InstKind::Load(Type::I64, v(0), 4)),
            inst(
                2,
                InstKind::BinOp(
                    BinOp::And,
                    v(1),
                    Operand::ConstI64(0xFFFF_FFFF_0000_FFFF_u64 as i64),
                ),
            ),
            inst(
                3,
                InstKind::ICmp(IPred::Eq, v(2), Operand::ConstI64(0x2A_0000_0001)),
            ),
        ];
        assert_eq!(
            cold_arms(&f(type_and_class)),
            vec![(BlockId(0), BlockId(1), P_SLOW_PATH)]
        );
        let one_calls = func(vec![
            block(0, test(0xFFFF, IPred::Eq, 1), cond_br(3, 1, 2)),
            block(1, vec![], Terminator::Ret(None)),
            block(2, vec![call()], Terminator::Ret(None)),
        ]);
        assert_eq!(
            cold_arms(&one_calls),
            vec![(BlockId(0), BlockId(2), P_SLOW_PATH)]
        );
    }

    /// The null test of a builtin prototype slot: the minted arm is
    /// cold whether or not anything on it calls; the same load of
    /// any other table predicts nothing.
    #[test]
    fn the_minted_arm_of_a_prototype_slot_probe_is_cold() {
        let probe = |sym: RuntimeStatic, pred| {
            vec![
                inst(0, InstKind::GlobalRef(GlobalTarget::Runtime(sym))),
                inst(1, InstKind::Load(Type::Ptr, v(0), 8)),
                inst(2, InstKind::PtrToInt(v(1))),
                inst(3, InstKind::ICmp(pred, v(2), Operand::ConstI64(0))),
            ]
        };
        let shape = |test| {
            func(vec![
                block(0, test, cond_br(3, 1, 2)),
                block(1, vec![], Terminator::Br(BlockId(3))),
                block(2, vec![], Terminator::Br(BlockId(3))),
                block(3, vec![], Terminator::Ret(None)),
            ])
        };
        let minted = shape(probe(RuntimeStatic::BuiltinProtoSlots, IPred::Ne));
        assert_eq!(
            cold_arms(&minted),
            vec![(BlockId(0), BlockId(1), P_SLOW_PATH)]
        );
        let flipped = shape(probe(RuntimeStatic::BuiltinProtoSlots, IPred::Eq));
        assert_eq!(
            cold_arms(&flipped),
            vec![(BlockId(0), BlockId(2), P_SLOW_PATH)]
        );
        assert!(cold_arms(&shape(probe(RuntimeStatic::ThrowActive, IPred::Ne))).is_empty());
    }

    /// The nullish check in front of a property read: the arm calls the
    /// raising helper, branches on the throw probe, and traps when
    /// nothing was thrown.
    #[test]
    fn an_arm_that_raises_is_cold() {
        let test = vec![inst(
            1,
            InstKind::ICmp(IPred::Eq, v(0), Operand::ConstPtrNull),
        )];
        let raise = vec![
            call(),
            inst(
                2,
                InstKind::GlobalRef(crate::ssa::GlobalTarget::Runtime(
                    crate::ssa::RuntimeStatic::ThrowActive,
                )),
            ),
            inst(3, InstKind::Load(Type::I64, v(2), 0)),
            inst(4, InstKind::ICmp(IPred::Ne, v(3), Operand::ConstI64(0))),
        ];
        let f = func(vec![
            block(0, test, cond_br(1, 1, 2)),
            block(1, raise, cond_br(4, 3, 4)),
            block(2, vec![], Terminator::Ret(None)),
            block(3, vec![], Terminator::Ret(None)),
            block(4, vec![], Terminator::Unreachable),
        ]);
        assert!(cold_arms(&f).contains(&(BlockId(0), BlockId(1), P_NEVER)));
    }

    /// A typed element read: the slot word, tested against NULL, whose
    /// null arm (`then` on `eq`, `else` on `ne`) only spells undefined.
    fn hole_read(pred: IPred, null_arm: Vec<Inst>) -> Function {
        let read = vec![
            inst(2, InstKind::LoadDynScaled8(Type::Ptr, v(0), v(1))),
            inst(3, InstKind::ICmp(pred, v(2), Operand::ConstPtrNull)),
        ];
        let elem = vec![inst(4, InstKind::Copy(Type::Ptr, v(2)))];
        let (t, e) = if pred == IPred::Eq { (1, 2) } else { (2, 1) };
        func(vec![
            block(0, read, cond_br(3, t, e)),
            block(1, null_arm, Terminator::Br(BlockId(3))),
            block(2, elem, Terminator::Br(BlockId(3))),
            block(3, vec![], Terminator::Ret(None)),
        ])
    }

    fn undef_cell(sym: RuntimeStatic) -> Vec<Inst> {
        vec![
            inst(5, InstKind::GlobalRef(GlobalTarget::Runtime(sym))),
            inst(4, InstKind::Copy(Type::Ptr, v(5))),
        ]
    }

    #[test]
    fn the_hole_arm_of_an_element_read_is_cold() {
        for sym in [RuntimeStatic::UndefCell, RuntimeStatic::StrUndefCell] {
            for pred in [IPred::Eq, IPred::Ne] {
                let f = hole_read(pred, undef_cell(sym));
                assert_eq!(cold_arms(&f), vec![(BlockId(0), BlockId(1), P_SLOW_PATH)]);
            }
        }
    }

    /// A null arm that does anything besides spell undefined, or spells
    /// some other global, is user code's null test: no prediction.
    #[test]
    fn a_null_arm_that_does_more_predicts_nothing() {
        let mut more = undef_cell(RuntimeStatic::UndefCell);
        more.push(call());
        let other = undef_cell(RuntimeStatic::ThrowActive);
        for arm in [more, other] {
            assert!(cold_arms(&hole_read(IPred::Eq, arm)).is_empty());
        }
    }
}
