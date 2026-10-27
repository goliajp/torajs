use super::*;
use torajs_core::ssa::{Block, BlockId, Inst, Terminator, Type, ValueInfo};

fn decl(name: &str) -> Function {
    Function {
        name: name.into(),
        params: vec![],
        ret: Type::Ptr,
        blocks: vec![],
        values: vec![],
        current_origin: None,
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
        mk(0, InstKind::Call(FuncId(0), vec![Operand::ConstI64(0)])),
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
            },
        ],
        ..Default::default()
    }
}

#[test]
fn a_fresh_any_array_is_never_null() {
    let mut m = module("__torajs_arr_alloc_any", vec![]);
    let stats = fold(&mut m);
    assert_eq!(stats.tests, 1);
    assert_eq!(stats.folded.branches, 1);
    let f = &m.funcs[1];
    assert_eq!(f.blocks[0].term, Terminator::Br(BlockId(1)));
    // the compare and the ptrtoint go; the call and its copy stay
    assert_eq!(f.blocks[0].insts.len(), 2);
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
