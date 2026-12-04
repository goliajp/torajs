use super::*;
use crate::str_append::test_support::{
    BODY, STR_CONCAT, STR_DROP, SUBSTR_CONCAT_SUBSTR_STR, SUBSTR_CONCAT_SUBSTR_SUBSTR, call,
    concat, drop_of, module_with_blocks, v,
};
use torajs_core::ssa::{BinOp, FuncId, IPred, StringId, StringLiteral};

fn inst(result: u32, kind: InstKind) -> Inst {
    Inst {
        result: Some(ValueId(result)),
        kind,
        origin: None,
    }
}

fn len_load(result: u32, of: u32) -> Inst {
    inst(result, InstKind::Load(Type::I32, v(of), STR_LEN_OFF))
}

fn zext(result: u32, of: u32) -> Inst {
    inst(result, InstKind::ZExtI32ToI64(v(of)))
}

fn copy_str(result: u32, of: u32) -> Inst {
    inst(result, InstKind::Copy(Type::Str, v(of)))
}

fn calls_in(func: &Function, blk: usize) -> Vec<FuncId> {
    func.blocks[blk]
        .insts
        .iter()
        .filter_map(|i| match i.kind {
            InstKind::Call(ref fid, _) => Some(fid.fid()),
            _ => None,
        })
        .collect()
}

fn blocks_calling(func: &Function, fid: FuncId) -> Vec<usize> {
    (0..func.blocks.len())
        .filter(|&b| calls_in(func, b).contains(&fid))
        .collect()
}

fn cond_br(func: &Function, blk: usize) -> (BlockId, BlockId) {
    let Terminator::CondBr {
        then_blk, else_blk, ..
    } = func.blocks[blk].term
    else {
        panic!("block {blk} ends in a test");
    };
    (then_blk, else_blk)
}

#[test]
fn a_measured_concat_becomes_a_length_sum_with_the_kernel_on_the_slow_arm() {
    let mut m = module_with_blocks(
        vec![vec![
            concat(10, 1, 2),
            len_load(11, 10),
            zext(12, 11),
            drop_of(10),
        ]],
        Terminator::Ret(Some(v(12))),
    );
    let stats = fold_concat_lens(&mut m);
    assert_eq!(stats.folded, 1);
    let f = &m.funcs[BODY];
    assert_eq!(f.blocks.len(), 5);
    for (pos, b) in f.blocks.iter().enumerate() {
        assert_eq!(b.id, BlockId(pos as u32));
    }
    // head: the two Str operands null-tested → slow | measure
    let head = &f.blocks[0];
    assert!(calls_in(f, 0).is_empty());
    assert!(matches!(
        head.insts[0].kind,
        InstKind::ICmp(IPred::Eq, _, Operand::ConstPtrNull)
    ));
    assert_eq!(cond_br(f, 0), (BlockId(4), BlockId(1)));
    // measure: two lengths widened, the sum and the bound test → slow | fast
    let measure = &f.blocks[1];
    assert!(matches!(
        measure.insts.last().map(|i| &i.kind),
        Some(InstKind::ICmp(
            IPred::Sgt,
            _,
            Operand::ConstI64(STR_MAX_LEN)
        ))
    ));
    assert_eq!(cond_br(f, 1), (BlockId(4), BlockId(2)));
    // fast: the sum, then the rest of the block
    assert_eq!(f.blocks[2].insts.len(), 1);
    assert_eq!(f.blocks[2].term, Terminator::Br(BlockId(3)));
    let join = &f.blocks[3];
    assert_eq!(
        join.insts.len(),
        2,
        "the load and its widening, both copies"
    );
    assert_eq!(join.insts[0].result, Some(ValueId(11)));
    assert!(matches!(join.insts[0].kind, InstKind::Copy(Type::I64, _)));
    assert_eq!(f.values[11].ty, Type::I64);
    assert_eq!(join.insts[1].result, Some(ValueId(12)));
    assert_eq!(join.insts[1].kind, InstKind::Copy(Type::I64, v(11)));
    assert_eq!(join.term, Terminator::Ret(Some(v(12))));
    // slow: the concat and its drop as they were, measuring what the
    // kernel answered (its left operand past the longest string)
    assert_eq!(calls_in(f, 4), vec![STR_CONCAT, STR_DROP]);
    assert_eq!(f.blocks[4].term, Terminator::Br(BlockId(3)));
    let slow = &f.blocks[4].insts;
    assert_eq!(slow[1].kind, InstKind::Load(Type::I32, v(10), STR_LEN_OFF));
    let widened = slow[2].result.expect("the widening defines a value");
    assert_eq!(
        slow[4].kind,
        InstKind::Copy(Type::I64, Operand::Value(widened))
    );
}

#[test]
fn a_view_operand_reads_its_i64_length_and_a_later_drop_is_moved() {
    let mut m = module_with_blocks(
        vec![
            vec![
                call(SUBSTR_CONCAT_SUBSTR_STR, 10, &[1, 2]),
                len_load(11, 10),
            ],
            vec![zext(12, 11), drop_of(10)],
        ],
        Terminator::Ret(Some(v(12))),
    );
    assert_eq!(fold_concat_lens(&mut m).folded, 1);
    let f = &m.funcs[BODY];
    // only the Str side is null-tested; the view's length is an i64 load
    assert_eq!(f.blocks[0].insts.len(), 1);
    let measure = &f.blocks[1];
    assert!(matches!(
        measure.insts[0].kind,
        InstKind::Load(Type::I64, _, SUBSTR_LEN_OFF)
    ));
    assert!(matches!(
        measure.insts[1].kind,
        InstKind::Load(Type::I32, _, _)
    ));
    assert_eq!(
        blocks_calling(f, STR_DROP),
        vec![5],
        "the drop sits on the slow arm only"
    );
    assert_eq!(calls_in(f, 5), vec![SUBSTR_CONCAT_SUBSTR_STR, STR_DROP]);
}

#[test]
fn two_view_operands_need_no_null_test_and_measure_in_the_head() {
    let mut m = module_with_blocks(
        vec![vec![
            call(SUBSTR_CONCAT_SUBSTR_SUBSTR, 10, &[1, 2]),
            len_load(11, 10),
            zext(12, 11),
            drop_of(10),
        ]],
        Terminator::Ret(Some(v(12))),
    );
    assert_eq!(fold_concat_lens(&mut m).folded, 1);
    let f = &m.funcs[BODY];
    assert_eq!(f.blocks.len(), 4);
    assert!(matches!(
        f.blocks[0].insts[0].kind,
        InstKind::Load(Type::I64, _, SUBSTR_LEN_OFF)
    ));
    assert_eq!(cond_br(f, 0), (BlockId(3), BlockId(1)));
    assert_eq!(calls_in(f, 3), vec![SUBSTR_CONCAT_SUBSTR_SUBSTR, STR_DROP]);
}

#[test]
fn a_cell_copied_between_two_concat_sites_folds_with_both() {
    // the shape the loop versions leave: one concat's result is
    // copied into the cell the other concat defines, and that
    // cell is measured and dropped on either exit
    let mut m = module_with_blocks(
        vec![
            vec![concat(10, 1, 2), len_load(11, 10), zext(12, 11)],
            vec![drop_of(10)],
            vec![copy_str(13, 10)],
            vec![concat(13, 1, 2)],
            vec![len_load(14, 13), zext(15, 14), drop_of(13)],
        ],
        Terminator::Ret(Some(v(15))),
    );
    assert_eq!(fold_concat_lens(&mut m).folded, 2);
    let f = &m.funcs[BODY];
    assert_eq!(blocks_calling(f, STR_CONCAT).len(), 2);
    assert_eq!(
        blocks_calling(f, STR_DROP),
        blocks_calling(f, STR_CONCAT),
        "each drop sits right after its concat on a slow arm"
    );
    let copies = f
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .filter(|i| matches!(i.kind, InstKind::Copy(Type::I64, Operand::Value(_))))
        .count();
    // two fast arms, two slow arms, one copy between the cells, two
    // loads, two widenings
    assert_eq!(copies, 9);
    assert!(
        f.blocks
            .iter()
            .flat_map(|b| &b.insts)
            .all(|i| !matches!(i.kind, InstKind::Copy(Type::Str, _)))
    );
}

#[test]
fn a_concat_read_in_any_other_way_is_left_alone() {
    // the result feeds another concat
    let mut m = module_with_blocks(
        vec![vec![
            concat(10, 1, 2),
            len_load(11, 10),
            zext(12, 11),
            call(STR_CONCAT, 13, &[10, 2]),
            drop_of(10),
            drop_of(13),
        ]],
        Terminator::Ret(None),
    );
    assert_eq!(fold_concat_lens(&mut m).folded, 0);
    // the length is read without being widened
    let mut m = module_with_blocks(
        vec![vec![concat(10, 1, 2), len_load(11, 10), drop_of(10)]],
        Terminator::Ret(Some(v(11))),
    );
    assert_eq!(fold_concat_lens(&mut m).folded, 0);
    // the cell is also defined by something other than a concat
    let mut m = module_with_blocks(
        vec![vec![
            concat(10, 1, 2),
            len_load(11, 10),
            zext(12, 11),
            drop_of(10),
            copy_str(10, 1),
            drop_of(10),
        ]],
        Terminator::Ret(Some(v(12))),
    );
    assert_eq!(fold_concat_lens(&mut m).folded, 0);
}

fn lit(result: u32, id: u32) -> Inst {
    inst(result, InstKind::StaticStrRef(StringId(id)))
}

fn with_strings(mut m: Module, strings: &[&str]) -> Module {
    m.strings = strings
        .iter()
        .map(|s| StringLiteral::encode_from_str(s))
        .collect();
    m
}

fn null_tests(func: &Function) -> Vec<Operand> {
    func.blocks
        .iter()
        .flat_map(|b| &b.insts)
        .filter_map(|i| match i.kind {
            InstKind::ICmp(IPred::Eq, op, Operand::ConstPtrNull) => Some(op),
            _ => None,
        })
        .collect()
}

#[test]
fn two_literals_measure_as_a_constant_their_readers_read() {
    let m = module_with_blocks(
        vec![vec![
            lit(1, 0),
            lit(2, 1),
            concat(10, 1, 2),
            len_load(11, 10),
            zext(12, 11),
            inst(13, InstKind::SiToFp(v(12))),
            drop_of(10),
        ]],
        Terminator::Ret(Some(v(13))),
    );
    let mut m = with_strings(m, &["  Hello42 word  ", "x"]);
    let stats = fold_concat_lens(&mut m);
    assert_eq!((stats.folded, stats.constant), (1, 1));
    let f = &m.funcs[BODY];
    assert_eq!(f.blocks.len(), 1, "no diamond");
    assert!(calls_in(f, 0).is_empty(), "neither the concat nor its drop");
    assert!(
        f.blocks[0]
            .insts
            .iter()
            .all(|i| i.result.is_none_or(|r| r.0 < 10)),
        "the length, its widening and the f64 of it are constants: {:?}",
        f.blocks[0].insts
    );
    assert_eq!(
        f.blocks[0].term,
        Terminator::Ret(Some(Operand::ConstF64(17.0)))
    );
}

#[test]
fn a_literal_side_is_neither_tested_nor_loaded_and_its_ref_goes_to_the_slow_arm() {
    let m = module_with_blocks(
        vec![vec![
            lit(2, 0),
            concat(10, 1, 2),
            len_load(11, 10),
            zext(12, 11),
            drop_of(10),
        ]],
        Terminator::Ret(Some(v(12))),
    );
    let mut m = with_strings(m, &["x"]);
    let stats = fold_concat_lens(&mut m);
    assert_eq!((stats.folded, stats.constant), (1, 0));
    let f = &m.funcs[BODY];
    assert_eq!(null_tests(f), vec![v(1)], "only the unknown side");
    let loads: Vec<&InstKind> = f.blocks[..4]
        .iter()
        .flat_map(|b| &b.insts)
        .map(|i| &i.kind)
        .filter(|k| matches!(k, InstKind::Load(..)))
        .collect();
    assert_eq!(loads, vec![&InstKind::Load(Type::I32, v(1), STR_LEN_OFF)]);
    assert!(
        f.blocks[1]
            .insts
            .iter()
            .any(|i| matches!(i.kind, InstKind::BinOp(BinOp::Add, _, Operand::ConstI64(1))))
    );
    // the literal is read only where the kernel runs
    let slow = &f.blocks[4].insts;
    assert_eq!(slow[0].kind, InstKind::StaticStrRef(StringId(0)));
    assert_eq!(calls_in(f, 4), vec![STR_CONCAT, STR_DROP]);
    assert!(
        f.blocks[..4]
            .iter()
            .flat_map(|b| &b.insts)
            .all(|i| !matches!(i.kind, InstKind::StaticStrRef(_)))
    );
}

#[test]
fn a_cell_a_literal_sets_on_only_one_path_is_not_a_literal() {
    let m = module_with_blocks(
        vec![
            vec![lit(1, 0)],
            vec![copy_str(1, 3)],
            vec![
                lit(2, 1),
                concat(10, 1, 2),
                len_load(11, 10),
                zext(12, 11),
                drop_of(10),
            ],
        ],
        Terminator::Ret(Some(v(12))),
    );
    let mut m = with_strings(m, &["ab", "x"]);
    let stats = fold_concat_lens(&mut m);
    assert_eq!((stats.folded, stats.constant), (1, 0));
    assert_eq!(null_tests(&m.funcs[BODY]), vec![v(1)]);
}

#[test]
fn literals_past_the_longest_string_keep_the_kernel() {
    let mut m = module_with_blocks(
        vec![vec![
            lit(1, 0),
            lit(2, 0),
            concat(10, 1, 2),
            len_load(11, 10),
            zext(12, 11),
            drop_of(10),
        ]],
        Terminator::Ret(Some(v(12))),
    );
    m.strings = vec![StringLiteral {
        bytes: Vec::new(),
        is_latin1: true,
        length: u32::MAX,
    }];
    let stats = fold_concat_lens(&mut m);
    assert_eq!((stats.folded, stats.constant), (1, 0));
    let f = &m.funcs[BODY];
    assert!(null_tests(f).is_empty());
    assert_eq!(blocks_calling(f, STR_CONCAT).len(), 1);
}

#[test]
fn a_view_joined_with_a_literal_loads_only_the_view() {
    let m = module_with_blocks(
        vec![vec![
            lit(2, 0),
            call(SUBSTR_CONCAT_SUBSTR_STR, 10, &[1, 2]),
            len_load(11, 10),
            zext(12, 11),
            drop_of(10),
        ]],
        Terminator::Ret(Some(v(12))),
    );
    let mut m = with_strings(m, &["x"]);
    assert_eq!(fold_concat_lens(&mut m).folded, 1);
    let f = &m.funcs[BODY];
    assert!(null_tests(f).is_empty());
    // the head reads the view's length itself: head · fast · join · slow
    assert_eq!(f.blocks.len(), 4);
    assert!(matches!(
        f.blocks[0].insts[0].kind,
        InstKind::Load(Type::I64, _, SUBSTR_LEN_OFF)
    ));
}

/// bb0 defines %1 and enters the loop bb1, which measures `%1 + 'x'`
/// and goes round on %20; `extra` lands in the loop after the drop.
fn loop_over(extra: Vec<Inst>) -> Module {
    let mut body = vec![
        lit(2, 0),
        concat(10, 1, 2),
        len_load(11, 10),
        zext(12, 11),
        drop_of(10),
    ];
    body.extend(extra);
    let mut m = module_with_blocks(
        vec![vec![copy_str(1, 3)], body, vec![]],
        Terminator::Ret(None),
    );
    m.funcs[BODY].blocks[1].term = Terminator::CondBr {
        cond: v(20),
        then_blk: BlockId(1),
        else_blk: BlockId(2),
    };
    with_strings(m, &["x"])
}

#[test]
fn an_operand_the_loop_only_reads_is_tested_once_before_it() {
    let mut m = loop_over(vec![]);
    let stats = fold_concat_lens(&mut m);
    assert_eq!((stats.folded, stats.invariant), (1, 1));
    let f = &m.funcs[BODY];
    // the null test moved to the way in, which branches to the two
    // blocks setting the flag
    assert_eq!(null_tests(f), vec![v(1)]);
    assert!(
        f.blocks[0]
            .insts
            .iter()
            .any(|i| matches!(i.kind, InstKind::ICmp(IPred::Eq, _, Operand::ConstPtrNull)))
    );
    let Terminator::CondBr { cond, .. } = f.blocks[1].term else {
        panic!("the loop head tests the flag");
    };
    assert!(
        f.blocks[1]
            .insts
            .iter()
            .all(|i| !matches!(i.kind, InstKind::Load(..) | InstKind::ICmp(..))),
        "nothing is measured in the loop: {:?}",
        f.blocks[1].insts
    );
    let Operand::Value(flag) = cond else {
        panic!("a flag cell")
    };
    let sets = f
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .filter(|i| i.result == Some(flag))
        .count();
    assert_eq!(sets, 2, "set on the NULL path and after measuring");
    assert_eq!(blocks_calling(f, STR_CONCAT).len(), 1);
}

#[test]
fn an_operand_the_loop_releases_is_tested_in_the_loop() {
    let mut m = loop_over(vec![drop_of(1)]);
    let stats = fold_concat_lens(&mut m);
    assert_eq!((stats.folded, stats.invariant), (1, 0));
}
