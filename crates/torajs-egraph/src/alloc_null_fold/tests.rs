use super::*;
use torajs_core::ssa::{BinOp, Block, BlockId, Inst, Terminator, Type, ValueInfo};

fn decl(name: &str) -> Function {
    Function {
        name: name.into(),
        params: vec![],
        ret: Type::Ptr,
        blocks: vec![],
        values: vec![],
        current_origin: None,
        origin: Default::default(),
    }
}

fn mk(result: u32, kind: InstKind) -> Inst {
    Inst {
        result: Some(ValueId(result)),
        kind,
        origin: None,
    }
}

fn v(i: u32) -> Operand {
    Operand::Value(ValueId(i))
}

/// b0: `%0 = call <alloc>(0); %1 = copy %0; %2 = ptrtoint %1;
/// %3 = icmp ne %2, 0; cond_br %3, b1, b2`; b1 returns 1, b2 returns 0.
/// `extra` goes in b0 after the compare.
fn module(alloc: &str, extra: Vec<Inst>) -> Module {
    let mut insts = vec![
        mk(
            0,
            InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                vec![Operand::ConstI64(0)],
            ),
        ),
        mk(1, InstKind::Copy(Type::Ptr, v(0))),
        mk(2, InstKind::PtrToInt(v(1))),
        mk(3, InstKind::ICmp(IPred::Ne, v(2), Operand::ConstI64(0))),
    ];
    insts.extend(extra);
    let ty = |t| ValueInfo { ty: t, name: None };
    Module {
        funcs: vec![
            decl(alloc),
            Function {
                name: "main".into(),
                params: vec![],
                ret: Type::I64,
                blocks: vec![
                    Block {
                        id: BlockId(0),
                        insts,
                        term: Terminator::CondBr {
                            cond: v(3),
                            then_blk: BlockId(1),
                            else_blk: BlockId(2),
                        },
                    },
                    Block {
                        id: BlockId(1),
                        insts: vec![],
                        term: Terminator::Ret(Some(Operand::ConstI64(1))),
                    },
                    Block {
                        id: BlockId(2),
                        insts: vec![],
                        term: Terminator::Ret(Some(Operand::ConstI64(0))),
                    },
                ],
                values: vec![
                    ty(Type::Ptr),
                    ty(Type::Ptr),
                    ty(Type::I64),
                    ty(Type::Bool),
                    ty(Type::I64),
                ],
                current_origin: None,
                origin: Default::default(),
            },
        ],
        ..Default::default()
    }
}

#[test]
fn a_fresh_any_array_is_never_null() {
    for alloc in [
        "__torajs_arr_alloc_any",
        "__torajs_arr_alloc_any_holes",
        "__torajs_arr_alloc_any_filled_f64",
    ] {
        let mut m = module(alloc, vec![]);
        let stats = fold(&mut m);
        assert_eq!(stats.tests, 1);
        assert_eq!(stats.folded.branches, 1);
        let f = &m.funcs[1];
        assert_eq!(f.blocks[0].term, Terminator::Br(BlockId(1)));
        // the compare and the ptrtoint go; the call and its copy stay
        assert_eq!(f.blocks[0].insts.len(), 2);
    }
}

#[test]
fn another_callee_keeps_its_null_test() {
    let mut m = module("__torajs_obj_lookup", vec![]);
    assert_eq!(fold(&mut m).tests, 0);
    assert!(matches!(
        m.funcs[1].blocks[0].term,
        Terminator::CondBr { .. }
    ));
}

#[test]
fn bits_read_elsewhere_stay() {
    let mut m = module(
        "__torajs_arr_alloc_any",
        vec![mk(4, InstKind::Copy(Type::I64, v(2)))],
    );
    assert_eq!(fold(&mut m).tests, 1);
    let f = &m.funcs[1];
    assert!(
        f.blocks[0]
            .insts
            .iter()
            .any(|i| matches!(i.kind, InstKind::PtrToInt(_)))
    );
}

#[test]
fn a_redefined_copy_is_not_trusted() {
    let mut m = module(
        "__torajs_arr_alloc_any",
        vec![mk(1, InstKind::IntToPtr(Operand::ConstI64(0)))],
    );
    assert_eq!(fold(&mut m).tests, 0);
}

const HOLEY_BIT: i64 = torajs_core::ssa::HEADER_WORD_ARR_ANY_HOLEY;
const MASK: i64 = 0x8448 << 48;
const ANY: i64 = 8 << 48;

/// An `any[]` element read of the answer of `alloc`: b0 tests the masked
/// flags for a dense cell (b1 reads the slot), b2 tests them without the
/// slot-hole bit and goes on to the slot test (b3) or the call (b4).
fn any_read(alloc: &str) -> Module {
    let blk = |id: u32, insts: Vec<Inst>, term: Terminator| Block {
        id: BlockId(id),
        insts,
        term,
    };
    let cond = |c: u32, t: u32, e: u32| Terminator::CondBr {
        cond: v(c),
        then_blk: BlockId(t),
        else_blk: BlockId(e),
    };
    let ret = |k: i64| Terminator::Ret(Some(Operand::ConstI64(k)));
    let and = |r, x, k| mk(r, InstKind::BinOp(BinOp::And, v(x), Operand::ConstI64(k)));
    let eq = |r, x, k| mk(r, InstKind::ICmp(IPred::Eq, v(x), Operand::ConstI64(k)));
    let ty = |t| ValueInfo { ty: t, name: None };
    let main = Function {
        name: "main".into(),
        params: vec![],
        ret: Type::I64,
        blocks: vec![
            blk(
                0,
                vec![
                    mk(
                        0,
                        InstKind::Call(
                            torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                            vec![Operand::ConstI64(4)],
                        ),
                    ),
                    mk(1, InstKind::Load(Type::I64, v(0), 0)),
                    and(2, 1, MASK),
                    eq(3, 2, ANY),
                ],
                cond(3, 1, 2),
            ),
            blk(
                1,
                vec![mk(
                    4,
                    InstKind::LoadDyn(Type::Any, v(0), Operand::ConstI64(0)),
                )],
                ret(1),
            ),
            blk(2, vec![and(5, 2, !HOLEY_BIT), eq(6, 5, ANY)], cond(6, 3, 4)),
            blk(3, vec![], ret(2)),
            blk(4, vec![], ret(3)),
        ],
        values: [
            Type::Ptr,
            Type::I64,
            Type::I64,
            Type::Bool,
            Type::Any,
            Type::I64,
            Type::Bool,
        ]
        .into_iter()
        .map(ty)
        .collect(),
        current_origin: None,
        origin: Default::default(),
    };
    Module {
        funcs: vec![decl(alloc), main],
        ..Default::default()
    }
}

/// A `new Array(n)` array's read goes straight to the slot-hole arm,
/// whose mask now reads the header word itself.
#[test]
fn a_new_array_read_takes_the_slot_hole_arm() {
    for alloc in [
        "__torajs_arr_alloc_any_holes",
        "__torajs_arr_alloc_any_filled_f64",
    ] {
        let mut m = any_read(alloc);
        assert_eq!(fold(&mut m).dense_tests, 1);
        let f = &m.funcs[1];
        // the dense test and its mask go, and so does the dense arm
        assert_eq!(f.blocks[0].insts.len(), 2);
        assert_eq!(f.blocks.len(), 4);
        let Terminator::Br(to) = f.blocks[0].term else {
            panic!("the dense test still branches: {:?}", f.blocks[0].term);
        };
        let arm = &f.blocks[to.0 as usize];
        assert_eq!(
            arm.insts[0].kind,
            InstKind::BinOp(BinOp::And, v(1), Operand::ConstI64(MASK & !HOLEY_BIT))
        );
    }
}

/// An array literal's read keeps both tests.
#[test]
fn a_literal_array_read_keeps_its_dense_test() {
    let mut m = any_read("__torajs_arr_alloc_any");
    assert_eq!(fold(&mut m).dense_tests, 0);
    let f = &m.funcs[1];
    assert!(matches!(f.blocks[0].term, Terminator::CondBr { .. }));
    assert_eq!(
        f.blocks[2].insts[0].kind,
        InstKind::BinOp(BinOp::And, v(2), Operand::ConstI64(!HOLEY_BIT))
    );
}
