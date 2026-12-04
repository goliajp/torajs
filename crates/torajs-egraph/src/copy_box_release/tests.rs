use super::*;
use torajs_core::ssa::{Block, IPred, Inst, Type, ValueId, ValueInfo};

fn mk(result: Option<u32>, kind: InstKind) -> Inst {
    Inst {
        result: result.map(ValueId),
        kind,
        origin: None,
    }
}

fn decl(name: &str) -> Function {
    Function {
        name: name.into(),
        params: vec![],
        ret: Type::Void,
        blocks: vec![],
        values: vec![],
        current_origin: None,
        origin: Default::default(),
    }
}

const SLOT: Operand = Operand::Value(ValueId(0));

fn release() -> Inst {
    mk(
        None,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
            vec![SLOT],
        ),
    )
}

/// b0: release %0 · br b1 | b1: release %0 · %1 = %0 == null ·
/// cond_br %1, b2, b1 | b2: ret — one release before a loop, one in it.
fn module() -> Module {
    let blocks = vec![
        Block {
            id: BlockId(0),
            insts: vec![release()],
            term: Terminator::Br(BlockId(1)),
        },
        Block {
            id: BlockId(1),
            insts: vec![
                release(),
                mk(
                    Some(1),
                    InstKind::ICmp(IPred::Eq, SLOT, Operand::ConstPtrNull),
                ),
            ],
            term: Terminator::CondBr {
                cond: Operand::Value(ValueId(1)),
                then_blk: BlockId(2),
                else_blk: BlockId(1),
            },
        },
        Block {
            id: BlockId(2),
            insts: vec![],
            term: Terminator::Ret(None),
        },
    ];
    let info = |ty| ValueInfo { ty, name: None };
    Module {
        funcs: vec![
            decl(ENTRY),
            decl(FREE),
            Function {
                name: "main".into(),
                params: vec![ValueId(0)],
                ret: Type::Void,
                blocks,
                values: vec![info(Type::Ptr), info(Type::Bool)],
                current_origin: None,
                origin: Default::default(),
            },
        ],
        ..Default::default()
    }
}

fn callers(f: &Function, callee: u32) -> Vec<BlockId> {
    f.blocks
        .iter()
        .filter(|b| {
            b.insts
                .iter()
                .any(|i| matches!(&i.kind, InstKind::Call(c, _) if c.0 == callee))
        })
        .map(|b| b.id)
        .collect()
}

#[test]
fn only_the_release_in_a_loop_is_opened() {
    let mut m = module();
    let s = open_loop_releases(&mut m);
    assert_eq!((s.opened, s.kept), (1, 1));
    let f = &m.funcs[2];
    assert_eq!(callers(f, 0), vec![BlockId(0)]);
    // the zero leg frees the block with its size
    let frees: Vec<&Inst> = f
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .filter(|i| matches!(&i.kind, InstKind::Call(c, _) if c.0 == 1))
        .collect();
    assert_eq!(frees.len(), 1);
    let InstKind::Call(_, args) = &frees[0].kind else {
        unreachable!()
    };
    assert!(matches!(args[1], Operand::ConstI64(16)));
    // what followed the call, and the loop's back edge, moved to the join
    let join = f
        .blocks
        .iter()
        .find(|b| b.insts.iter().any(|i| i.result == Some(ValueId(1))))
        .unwrap();
    assert_ne!(join.id, BlockId(1));
    let Terminator::CondBr {
        then_blk, else_blk, ..
    } = join.term
    else {
        panic!("{:?}", join.term)
    };
    assert_eq!((then_blk, else_blk), (BlockId(2), BlockId(1)));
    // the loop still closes through the opened release
    let loops = LoopAnalysis::compute(f, &DominatorTree::compute(f));
    assert!(loops.nest_depth(join.id) > 0);
}

#[test]
fn a_module_without_the_release_is_left_alone() {
    let mut m = module();
    m.funcs[0].name = "__torajs_other".into();
    let s = open_loop_releases(&mut m);
    assert_eq!((s.opened, s.kept), (0, 0));
    assert_eq!(callers(&m.funcs[2], 0), vec![BlockId(0), BlockId(1)]);
}
