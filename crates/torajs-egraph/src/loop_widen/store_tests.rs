use crate::test_support::call_to;
use torajs_core::ssa::{
    BinOp, Block, BlockId, FPred, FuncId, Function, IPred, Inst, InstKind, Module, Operand,
    Terminator, Type, ValueId, ValueInfo, VecInst, VecShape,
};

use super::store_interp::run;
use super::widen_store_loops;

pub(super) const D: i64 = 0x1_0000;

pub(super) fn v(n: u32) -> Operand {
    Operand::Value(ValueId(n))
}

pub(super) fn c(k: i64) -> Operand {
    Operand::ConstI64(k)
}

pub(super) fn def(r: u32, kind: InstKind) -> Inst {
    Inst {
        result: Some(ValueId(r)),
        kind,
        origin: None,
    }
}

pub(super) fn eff(kind: InstKind) -> Inst {
    Inst {
        result: None,
        kind,
        origin: None,
    }
}

pub(super) fn block(id: u32, insts: Vec<Inst>, term: Terminator) -> Block {
    Block {
        id: BlockId(id),
        insts,
        term,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Slot {
    /// `xs[i] = i`
    Int,
    /// `xs[i] = sitofp i`, the conversion in the header
    HeaderF64,
    /// `xs[i] = sitofp i`, the conversion in the body
    BodyF64,
}

/// `for (i = i0; i < K; i++) D[i] = f(i)` with the counters merged:
/// %0 D, %1 K, %2 i0, %3 i, %4 header sitofp, %5 test, %6 body
/// sitofp, %7 i + 1; %8 and up are free i64 values.
pub(super) fn fill(slot: Slot) -> Function {
    let ty = |t| ValueInfo { ty: t, name: None };
    let mut values: Vec<ValueInfo> = (0..20).map(|_| ty(Type::I64)).collect();
    values[4] = ty(Type::F64);
    values[5] = ty(Type::Bool);
    values[6] = ty(Type::F64);
    let mut head = vec![def(5, InstKind::ICmp(IPred::Slt, v(3), v(1)))];
    let mut body = Vec::new();
    let x = match slot {
        Slot::Int => v(3),
        Slot::HeaderF64 => {
            head.insert(0, def(4, InstKind::SiToFp(v(3))));
            v(4)
        }
        Slot::BodyF64 => {
            body.push(def(6, InstKind::SiToFp(v(3))));
            v(6)
        }
    };
    body.push(eff(InstKind::StoreDynScaled8(x, v(0), v(3))));
    let blocks = vec![
        block(
            0,
            vec![def(3, InstKind::Copy(Type::I64, v(2)))],
            Terminator::Br(BlockId(1)),
        ),
        block(
            1,
            head,
            Terminator::CondBr {
                cond: v(5),
                then_blk: BlockId(2),
                else_blk: BlockId(4),
            },
        ),
        block(2, body, Terminator::Br(BlockId(3))),
        block(
            3,
            vec![
                def(7, InstKind::BinOp(BinOp::Add, v(3), c(1))),
                def(3, InstKind::Copy(Type::I64, v(7))),
            ],
            Terminator::Br(BlockId(1)),
        ),
        block(4, vec![], Terminator::Ret(Some(v(3)))),
    ];
    Function {
        name: "fill".into(),
        params: vec![ValueId(0), ValueId(1), ValueId(2)],
        ret: Type::I64,
        blocks,
        values,
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    }
}

pub(super) fn widened(func: Function) -> (u32, Function) {
    let mut m = Module::default();
    m.funcs.push(func);
    let stats = widen_store_loops(&mut m);
    (stats.loops_widened, m.funcs.pop().unwrap())
}

/// Run the scalar and the widened function on the same arguments; the
/// widened run's vector store count.
fn same_run(slot: Slot, k: i64, i0: i64) -> usize {
    let scalar = fill(slot);
    let (n, wide) = widened(scalar.clone());
    assert_eq!(n, 1);
    let (a, b) = (run(&scalar, [D, k, i0]), run(&wide, [D, k, i0]));
    assert_eq!(a.mem, b.mem, "slot {:?} K {k} i0 {i0}", slot as u8);
    assert_eq!(a.ret, b.ret);
    b.vector_stores
}

/// Full steps of 8 the vector path takes from `i0` to `k`.
pub(super) fn steps(k: i64, i0: i64) -> usize {
    if i0 < 0 || k <= i0 {
        return 0;
    }
    (k.wrapping_sub(i0) / 8) as usize
}

#[test]
fn int_fill_matches_the_scalar_loop() {
    for i0 in [0, 3, -1] {
        for trip in 0..=40 {
            let vs = same_run(Slot::Int, i0 + trip, i0);
            assert_eq!(vs, 4 * steps(i0 + trip, i0), "trip {trip} i0 {i0}");
        }
    }
}

#[test]
fn f64_fill_matches_the_scalar_loop_across_2_pow_53() {
    let i0 = (1i64 << 53) - 4;
    for slot in [Slot::HeaderF64, Slot::BodyF64] {
        for trip in [0, 7, 8, 9, 16, 17, 40] {
            let vs = same_run(slot, i0 + trip, i0);
            assert_eq!(vs, 4 * steps(i0 + trip, i0));
        }
    }
    let (_, wide) = widened(fill(Slot::HeaderF64));
    let cvt = |i: &Inst| matches!(i.kind, InstKind::Vec(VecInst::SiToFp(_)));
    let cvts = wide.blocks.iter().flat_map(|b| &b.insts).filter(|i| cvt(i));
    assert_eq!(cvts.count(), 4);
    for r in wide.blocks.iter().flat_map(|b| &b.insts).filter(|i| cvt(i)) {
        let ty = wide.value_type(r.result.unwrap());
        assert_eq!(ty, Type::Vec(VecShape::F64x2));
    }
}

#[test]
fn short_trips_and_turned_away_entries_match() {
    for trip in 0..=17 {
        same_run(Slot::Int, 5 + trip, 5);
        same_run(Slot::BodyF64, 5 + trip, 5);
    }
    // i >= K, a negative K, a start below zero with a long trip
    assert_eq!(same_run(Slot::Int, 3, 10), 0);
    assert_eq!(same_run(Slot::Int, -5, 0), 0);
    assert_eq!(same_run(Slot::Int, 30, -2), 0);
    // the bound at i64::MAX: `K - i` and the lane steps stay in range
    // and the slot addresses wrap as the scalar loop's do
    let i0 = i64::MAX - 20;
    assert_eq!(same_run(Slot::Int, i64::MAX, i0), 8);
    assert_eq!(same_run(Slot::BodyF64, i64::MAX, i0), 8);
}

#[test]
fn a_step_writes_its_four_vectors_in_address_order_and_reads_nothing() {
    let (_, wide) = widened(fill(Slot::BodyF64));
    let step = wide
        .blocks
        .iter()
        .find(|b| {
            b.insts
                .iter()
                .any(|i| matches!(i.kind, InstKind::Store(..)))
        })
        .expect("a vector step");
    let offsets: Vec<u64> = step
        .insts
        .iter()
        .filter_map(|i| match i.kind {
            InstKind::Store(_, _, off) => Some(off),
            _ => None,
        })
        .collect();
    assert_eq!(offsets, [0, 16, 32, 48]);
    let reads = step.insts.iter().any(|i| {
        matches!(
            i.kind,
            InstKind::Load(..) | InstKind::LoadDyn(..) | InstKind::LoadDynScaled8(..)
        )
    });
    assert!(!reads);
    assert!(matches!(step.term, Terminator::CondBr { then_blk, .. } if then_blk == step.id));
}

#[test]
fn store_dyn_with_a_shifted_counter_is_widened() {
    let mut f = fill(Slot::Int);
    f.blocks[2].insts = vec![
        def(8, InstKind::BinOp(BinOp::Shl, v(3), c(3))),
        eff(InstKind::StoreDyn(v(3), v(0), v(8))),
    ];
    let (n, wide) = widened(f.clone());
    assert_eq!(n, 1);
    for trip in [0, 8, 13] {
        let (a, b) = (run(&f, [D, trip, 0]), run(&wide, [D, trip, 0]));
        assert_eq!(a.mem, b.mem);
    }
}

/// One way off the shape per case; each leaves the function as it was.
fn assert_refused(name: &str, f: Function) {
    let (n, after) = widened(f.clone());
    assert_eq!(n, 0, "{name}");
    assert_eq!(after, f, "{name}");
}

fn with(edit: impl FnOnce(&mut Function)) -> Function {
    let mut f = fill(Slot::Int);
    edit(&mut f);
    f
}

#[test]
fn each_way_off_the_shape_keeps_the_loop_scalar() {
    let call = eff(call_to(FuncId(0), vec![]));
    assert_refused("call", with(|f| f.blocks[2].insts.insert(0, call)));
    assert_refused(
        "branch",
        with(|f| {
            f.blocks[2].term = Terminator::CondBr {
                cond: v(5),
                then_blk: BlockId(3),
                else_blk: BlockId(5),
            };
            f.blocks.push(block(5, vec![], Terminator::Br(BlockId(3))));
        }),
    );
    assert_refused(
        "step of 2",
        with(|f| f.blocks[3].insts[0] = def(7, InstKind::BinOp(BinOp::Add, v(3), c(2)))),
    );
    assert_refused(
        "two writes",
        with(|f| {
            let again = f.blocks[2].insts[0].clone();
            f.blocks[2].insts.push(again);
        }),
    );
    for idx in [v(3), v(7)] {
        assert_refused(
            "a read",
            with(|f| {
                let read = def(8, InstKind::LoadDynScaled8(Type::I64, v(0), idx));
                f.blocks[2].insts.insert(0, read);
            }),
        );
    }
    assert_refused(
        "write index not the counter",
        with(|f| {
            let step = f.blocks[3].insts.remove(0);
            f.blocks[2].insts = vec![step, eff(InstKind::StoreDynScaled8(v(3), v(0), v(7)))];
        }),
    );
    assert_refused(
        "store_dyn offset shl 4",
        with(|f| {
            f.blocks[2].insts = vec![
                def(8, InstKind::BinOp(BinOp::Shl, v(3), c(4))),
                eff(InstKind::StoreDyn(v(3), v(0), v(8))),
            ];
        }),
    );
    assert_refused(
        "offset load",
        with(|f| {
            f.blocks[2]
                .insts
                .insert(0, def(8, InstKind::Load(Type::I64, v(0), 16)))
        }),
    );
    assert_refused(
        "bound defined in the loop",
        with(|f| f.blocks[1].insts[0] = def(5, InstKind::ICmp(IPred::Slt, v(3), v(7)))),
    );
    assert_refused(
        "body value live at the exit",
        with(|f| f.blocks[4].term = Terminator::Ret(Some(v(7)))),
    );
    assert_refused(
        "a third counter def",
        with(|f| {
            let start = def(3, InstKind::Copy(Type::I64, c(0)));
            f.blocks[0].insts.push(start);
        }),
    );
    assert_refused(
        "header holds more than the test",
        with(|f| {
            let extra = def(8, InstKind::BinOp(BinOp::Add, v(3), c(0)));
            f.blocks[1].insts.insert(0, extra);
        }),
    );
    assert_refused(
        "counter copied as i32",
        with(|f| {
            f.values[8].ty = Type::I32;
            f.blocks[2].insts = vec![
                def(8, InstKind::Copy(Type::I32, v(3))),
                def(6, InstKind::SiToFp(v(8))),
                eff(InstKind::StoreDynScaled8(v(6), v(0), v(3))),
            ];
        }),
    );
    assert_refused(
        "slot base defined in the loop",
        with(|f| f.blocks[2].insts[0] = eff(InstKind::StoreDynScaled8(v(3), v(3), v(3)))),
    );
    assert_refused(
        "slot value not the counter",
        with(|f| f.blocks[2].insts[0] = eff(InstKind::StoreDynScaled8(v(2), v(0), v(3)))),
    );
    assert_refused(
        "work after the step",
        with(|f| {
            f.blocks[3]
                .insts
                .push(def(8, InstKind::BinOp(BinOp::Add, v(3), c(0))))
        }),
    );
    assert_refused(
        "float op",
        with(|f| {
            f.values[9].ty = Type::F64;
            let fadd = InstKind::BinOp(BinOp::FAdd, v(6), Operand::ConstF64(1.0));
            f.blocks[2].insts = vec![
                def(6, InstKind::SiToFp(v(3))),
                def(9, fadd),
                eff(InstKind::StoreDynScaled8(v(9), v(0), v(3))),
            ];
        }),
    );
    assert_refused(
        "fcmp test",
        with(|f| {
            f.blocks[1].insts = vec![
                def(4, InstKind::SiToFp(v(3))),
                def(5, InstKind::FCmp(FPred::Olt, v(4), Operand::ConstF64(9.0))),
            ];
        }),
    );
}
