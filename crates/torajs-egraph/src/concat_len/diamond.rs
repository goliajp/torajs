//! The diamond one measured concat becomes.

use crate::cfg_edit::{emit, new_block, renumber};
use crate::float_demote::{push_value, split_block_at};
use crate::str_append::kernels::{Kernels, Kind};
use crate::str_facts::StrFact;

use torajs_core::ssa::{
    BinOp, BlockId, Function, IPred, Inst, InstKind, Operand, Terminator, Type, ValueId,
    visit_terminator_values, visit_value_operands,
};

use super::{STR_LEN_OFF, STR_MAX_LEN, SUBSTR_LEN_OFF};

/// One operand of the concat and what its definition states.
#[derive(Clone, Copy)]
pub(super) struct Side {
    pub op: Operand,
    pub kind: Kind,
    pub fact: StrFact,
}

/// head:    null tests on the Str operands → slow | measure
/// measure: lengths, sum, bound test → slow | fast
/// fast:    `n = sum` → join
/// slow:    the concat, `n` = the length of its answer, its drop → join
/// join:    the rest of the block
///
/// A side known non-NULL is not tested and a side of known length is
/// not loaded; with nothing to null-test the lengths are read in the
/// head itself. With `pre`, the loop's single way in, the tests are
/// made there instead (`invariant`) and the head branches on their
/// flag. Answers how many blocks it appended past the last one it
/// left to scan.
pub(super) fn fold_site(
    func: &mut Function,
    kernels: &Kernels,
    head: BlockId,
    at: usize,
    n: ValueId,
    sides: [Side; 2],
    pre: Option<BlockId>,
) -> usize {
    let [left, right] = sides;
    let literals = slow_only_literals(func, head, at, sides);
    let fast = new_block(func);
    let join = split_block_at(func, head, &[at])[0];
    let slow = new_block(func);

    let concat = func.blocks[join.0 as usize].insts.remove(0);
    let origin = concat.origin;
    let r = concat.result.expect("a concat defines its result");
    let head_insts = &mut func.blocks[head.0 as usize].insts;
    let mut moved: Vec<Inst> = Vec::new();
    for i in literals.into_iter().rev() {
        moved.insert(0, head_insts.remove(i));
    }
    let slow_block = &mut func.blocks[slow.0 as usize];
    slow_block.insts.extend(moved);
    slow_block.insts.push(concat);
    let answer = length(
        func,
        slow,
        Side {
            op: Operand::Value(r),
            kind: Kind::Str,
            fact: StrFact::default(),
        },
    );
    let slow_block = &mut func.blocks[slow.0 as usize];
    slow_block.insts.push(Inst {
        result: None,
        kind: InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(kernels.str_drop),
            vec![Operand::Value(r)],
        ),
        origin,
    });
    slow_block.insts.push(Inst {
        result: Some(n),
        kind: InstKind::Copy(Type::I64, answer),
        origin,
    });
    slow_block.term = Terminator::Br(join);

    if let Some(pre) = pre {
        return tests_before_loop(func, head, pre, n, sides, [fast, join, slow]);
    }
    let nulls: Vec<Operand> = sides
        .into_iter()
        .filter(|side| side.kind == Kind::Str && !side.fact.non_null)
        .map(|Side { op, .. }| {
            emit(
                func,
                head,
                Type::Bool,
                InstKind::ICmp(IPred::Eq, op, Operand::ConstPtrNull),
            )
        })
        .collect();
    let measure = match any_of(func, head, nulls) {
        Some(null) => {
            let measure = new_block(func);
            func.blocks[head.0 as usize].term = Terminator::CondBr {
                cond: null,
                then_blk: slow,
                else_blk: measure,
            };
            Some(measure)
        }
        None => None,
    };
    let test = measure.unwrap_or(head);
    let la = length(func, test, left);
    let lb = length(func, test, right);
    let sum = emit(func, test, Type::I64, InstKind::BinOp(BinOp::Add, la, lb));
    let over = emit(
        func,
        test,
        Type::Bool,
        InstKind::ICmp(IPred::Sgt, sum, Operand::ConstI64(STR_MAX_LEN)),
    );
    func.blocks[test.0 as usize].term = Terminator::CondBr {
        cond: over,
        then_blk: slow,
        else_blk: fast,
    };

    func.blocks[fast.0 as usize].insts.push(Inst {
        result: Some(n),
        kind: InstKind::Copy(Type::I64, sum),
        origin,
    });
    func.blocks[fast.0 as usize].term = Terminator::Br(join);

    // measure · fast · join follow the head; the slow arm stays last
    let appended = if measure.is_some() { 4 } else { 3 };
    let tail = &mut func.blocks[head.0 as usize + 1..];
    tail.rotate_right(appended);
    if measure.is_some() {
        tail[..4].rotate_left(3);
    }
    tail[appended - 1..].rotate_left(1);
    renumber(func);
    1
}

/// The head branches on a flag `pre` sets once: NULL on either tested
/// side, or the sum past the bound. `fast` · `join` follow the head,
/// the slow arm and the blocks the tests need go last.
fn tests_before_loop(
    func: &mut Function,
    head: BlockId,
    pre: BlockId,
    n: ValueId,
    sides: [Side; 2],
    [fast, join, slow]: [BlockId; 3],
) -> usize {
    let flag = push_value(&mut func.values, Type::Bool);
    let sum = push_value(&mut func.values, Type::I64);
    func.blocks[head.0 as usize].term = Terminator::CondBr {
        cond: Operand::Value(flag),
        then_blk: slow,
        else_blk: fast,
    };
    let fast_block = &mut func.blocks[fast.0 as usize];
    fast_block
        .insts
        .push(set(n, Type::I64, Operand::Value(sum)));
    fast_block.term = Terminator::Br(join);
    let tail = &mut func.blocks[head.0 as usize + 1..];
    tail.rotate_right(3);
    tail[2..].rotate_left(1);
    let pre = BlockId(
        func.blocks
            .iter()
            .position(|b| b.id == pre)
            .expect("the preheader is a block") as u32,
    );
    renumber(func);

    let nulls: Vec<Operand> = sides
        .into_iter()
        .filter(|side| side.kind == Kind::Str && !side.fact.non_null)
        .map(|Side { op, .. }| {
            emit(
                func,
                pre,
                Type::Bool,
                InstKind::ICmp(IPred::Eq, op, Operand::ConstPtrNull),
            )
        })
        .collect();
    let Some(null) = any_of(func, pre, nulls) else {
        measure_into(func, pre, sides, flag, sum);
        return 1;
    };
    let on_null = new_block(func);
    let measure = new_block(func);
    let enter = new_block(func);
    let into_loop = std::mem::replace(
        &mut func.blocks[pre.0 as usize].term,
        Terminator::CondBr {
            cond: null,
            then_blk: on_null,
            else_blk: measure,
        },
    );
    let null_block = &mut func.blocks[on_null.0 as usize];
    null_block
        .insts
        .push(set(flag, Type::Bool, Operand::ConstBool(true)));
    null_block
        .insts
        .push(set(sum, Type::I64, Operand::ConstI64(0)));
    null_block.term = Terminator::Br(enter);
    measure_into(func, measure, sides, flag, sum);
    func.blocks[measure.0 as usize].term = Terminator::Br(enter);
    func.blocks[enter.0 as usize].term = into_loop;
    4
}

/// The lengths, their sum and the bound test, read in `block` and
/// left in `flag` and `sum`.
fn measure_into(
    func: &mut Function,
    block: BlockId,
    [l, r]: [Side; 2],
    flag: ValueId,
    sum: ValueId,
) {
    let la = length(func, block, l);
    let lb = length(func, block, r);
    let total = emit(func, block, Type::I64, InstKind::BinOp(BinOp::Add, la, lb));
    let over = emit(
        func,
        block,
        Type::Bool,
        InstKind::ICmp(IPred::Sgt, total, Operand::ConstI64(STR_MAX_LEN)),
    );
    let insts = &mut func.blocks[block.0 as usize].insts;
    insts.push(set(flag, Type::Bool, over));
    insts.push(set(sum, Type::I64, total));
}

fn set(cell: ValueId, ty: Type, from: Operand) -> Inst {
    Inst {
        result: Some(cell),
        kind: InstKind::Copy(ty, from),
        origin: None,
    }
}

/// `tests` ORed into one flag, read in `block`; `None` for no tests.
fn any_of(func: &mut Function, block: BlockId, tests: Vec<Operand>) -> Option<Operand> {
    let mut tests = tests.into_iter();
    let first = tests.next()?;
    Some(tests.fold(first, |acc, next| {
        let a = emit(func, block, Type::I64, InstKind::ZExtBoolToI64(acc));
        let b = emit(func, block, Type::I64, InstKind::ZExtBoolToI64(next));
        let or = emit(func, block, Type::I64, InstKind::BinOp(BinOp::Or, a, b));
        emit(
            func,
            block,
            Type::Bool,
            InstKind::ICmp(IPred::Ne, or, Operand::ConstI64(0)),
        )
    }))
}

/// The positions in `head`, before the concat at `at`, of the
/// `static_str_ref`s of known-length sides that nothing but the concat
/// reads: once the lengths are constants only the slow arm needs them.
fn slow_only_literals(func: &Function, head: BlockId, at: usize, sides: [Side; 2]) -> Vec<usize> {
    let mut found: Vec<usize> = Vec::new();
    for side in sides {
        let Operand::Value(x) = side.op else { continue };
        if side.fact.len.is_none() || reads_of(func, x) != 1 {
            continue;
        }
        let insts = &func.blocks[head.0 as usize].insts[..at];
        if let Some(i) = insts.iter().position(|inst| {
            inst.result == Some(x) && matches!(inst.kind, InstKind::StaticStrRef(_))
        }) && !found.contains(&i)
        {
            found.push(i);
        }
    }
    found.sort_unstable();
    found
}

/// How many operands, instructions' and terminators', read `x`.
fn reads_of(func: &Function, x: ValueId) -> u32 {
    let mut n = 0;
    for block in &func.blocks {
        for inst in &block.insts {
            visit_value_operands(&inst.kind, |v| n += u32::from(v == x));
        }
        visit_terminator_values(&block.term, |v| n += u32::from(v == x));
    }
    n
}

/// The operand's length as an i64, read in `block` unless known.
fn length(func: &mut Function, block: BlockId, Side { op, kind, fact }: Side) -> Operand {
    if let Some(len) = fact.len {
        return Operand::ConstI64(i64::from(len));
    }
    match kind {
        Kind::Str => {
            let l = emit(
                func,
                block,
                Type::I32,
                InstKind::Load(Type::I32, op, STR_LEN_OFF),
            );
            emit(func, block, Type::I64, InstKind::ZExtI32ToI64(l))
        }
        Kind::Substr => emit(
            func,
            block,
            Type::I64,
            InstKind::Load(Type::I64, op, SUBSTR_LEN_OFF),
        ),
    }
}
