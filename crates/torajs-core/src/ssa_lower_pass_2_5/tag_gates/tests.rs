//! Hand-built layouts and modules: what a slot holds, and what each
//! verdict leaves of a stand-in test.

use super::*;
use crate::ssa::{BinOp, CallTarget, IPred, Kernel};
use crate::ssa_lower_emit_drop_value::leaf_arr::LEAF_OBJS;
use crate::ssa_lower_intrinsics_obj_capture::TAG_GATE_MARK_SYM as MARK;

fn layout(fields: &[(&str, Type)]) -> Vec<(PropKey, Type)> {
    fields
        .iter()
        .map(|(n, t)| (PropKey::from(*n), *t))
        .collect()
}

#[test]
fn a_wider_cell_with_a_reference_field_is_not_the_slots_own() {
    let layouts = [
        layout(&[("n", Type::I64)]),
        layout(&[("n", Type::I64), ("o", Type::Obj(StructId(1)))]),
        layout(&[("n", Type::I64), ("m", Type::F64)]),
    ];
    let closed = [false; 3];
    let widens = [(StructId(1), StructId(0))];
    let own = Holds::Own;
    assert_eq!(holds(&layouts, &widens, &closed), [Holds::Wider, own, own]);
    let widens = [(StructId(2), StructId(0))];
    assert_eq!(holds(&layouts, &widens, &closed), [own; 3]);
}

#[test]
fn a_reference_field_two_paths_away_counts() {
    let layouts = [
        layout(&[("n", Type::I64)]),
        layout(&[("n", Type::I64), ("m", Type::F64)]),
        layout(&[("n", Type::I64), ("m", Type::F64), ("s", Type::Str)]),
    ];
    let widens = [(StructId(1), StructId(0)), (StructId(2), StructId(1))];
    let got = holds(&layouts, &widens, &[false; 3]);
    assert_eq!(got, [Holds::Wider, Holds::Wider, Holds::Own]);
}

#[test]
fn a_shared_field_typed_otherwise_counts() {
    let layouts = [
        layout(&[("n", Type::I64)]),
        layout(&[("n", Type::Str), ("m", Type::F64)]),
    ];
    let widens = [(StructId(1), StructId(0))];
    let got = holds(&layouts, &widens, &[false; 2]);
    assert_eq!(got, [Holds::Wider, Holds::Own]);
}

#[test]
fn an_open_sid_holds_anything_with_no_path_recorded() {
    let layouts = [layout(&[("n", Type::I64)]), layout(&[("k", Type::I64)])];
    let got = holds(&layouts, &[], &[true, false]);
    assert_eq!(got, [Holds::Any, Holds::Own]);
}

const BY_HEADER_FN: FuncId = FuncId(0);
const BY_ROW_FN: FuncId = FuncId(1);
const LEAF_FN: FuncId = FuncId(2);
const HEAP_FN: FuncId = FuncId(3);
const MARK_FN: FuncId = FuncId(4);
const MAIN: usize = 5;
// the sized frees and their twins: declared after `main`, no call of them
const NONE_FN: FuncId = FuncId(6);

fn frees(m: &Module) -> Frees {
    let k = |fid| m.kernel(fid).expect("declared as a kernel");
    Frees {
        by_header: k(BY_HEADER_FN),
        by_row: k(BY_ROW_FN),
        sized: k(NONE_FN),
        by_cell: k(NONE_FN),
        leaf: k(LEAF_FN),
        leaf_by_cell: k(NONE_FN),
        arr_heap: k(HEAP_FN),
        mark: k(MARK_FN),
    }
}

/// Three layouts; `main` drops a cell of each behind a stand-in test
/// and releases an array of each through the leaf kernel.
fn module() -> Module {
    let mut m = Module {
        struct_layouts: vec![layout(&[("n", Type::I64)]); 3],
        ..Default::default()
    };
    let (by_header, by_row) = ("__torajs_value_drop_heap", "__torajs_obj_drop_rc");
    for name in [by_header, by_row, LEAF_OBJS, arrays::ARR_DROP_HEAP, MARK] {
        let mut f = Function::new(name, Type::Void);
        f.add_param(Type::Ptr, "p");
        Kernel::declare_outside_table(&mut m, f);
    }
    let mut f = Function::new("main", Type::Void);
    let mut cur = f.add_block();
    for sid in 0..3u32 {
        let ty = Type::Obj(StructId(sid));
        let cell = Operand::Value(f.append_inst(cur, InstKind::AllocaBytes(40), ty, None));
        let (gate, dec, after) = (f.add_block(), f.add_block(), f.add_block());
        f.set_term(cur, Terminator::Br(gate));
        let mark = InstKind::call(crate::ssa::CallTarget::post_settle(MARK_FN), vec![cell]);
        let own = Operand::Value(f.append_inst(gate, mark, Type::Bool, None));
        f.set_term(
            gate,
            Terminator::CondBr {
                cond: own,
                then_blk: dec,
                else_blk: after,
            },
        );
        f.set_term(dec, Terminator::Br(after));
        let arr = Operand::Value(f.append_inst(after, InstKind::AllocaBytes(40), Type::Ptr, None));
        let args = vec![arr, Operand::ConstI64(40), Operand::ConstI64(sid as i64)];
        f.append_void(
            after,
            InstKind::call(crate::ssa::CallTarget::post_settle(LEAF_FN), args),
        );
        cur = after;
    }
    f.set_term(cur, Terminator::Ret(None));
    m.funcs.push(f);
    Kernel::declare_outside_table(&mut m, Function::new("none", Type::Void));
    m
}

fn by_sid(sid: u32) -> Holds {
    [Holds::Own, Holds::Wider, Holds::Any][sid as usize]
}

fn calls(m: &Module, fid: FuncId) -> usize {
    let insts = m.funcs[MAIN].blocks.iter().flat_map(|b| &b.insts);
    insts
        .filter(|i| matches!(&i.kind, InstKind::Call(f, _) if f.fid() == fid))
        .count()
}

#[test]
fn each_verdict_settles_its_stand_in_and_none_is_left() {
    let mut m = module();
    let fr = frees(&m);
    assert_eq!(marks_left(&m, m.kernel(MARK_FN).unwrap()), 3);
    let blocks = m.funcs[MAIN].blocks.len();
    let tags = HashMap::from([(1, vec![7]), (2, vec![8, 9])]);
    let (kept, found, _) = settle(&mut m, &fr, by_sid, &tags, |_| true);
    assert_eq!((kept.len(), found), (2, 3));
    assert_eq!(marks_left(&m, m.kernel(MARK_FN).unwrap()), 0);
    // a miss leg for each test that stayed, none for the slot's own
    assert_eq!(m.funcs[MAIN].blocks.len(), blocks + 2);
    // own: no release but the walk's; wider: by row; any: by header
    assert_eq!(calls(&m, BY_ROW_FN), 1);
    assert_eq!(calls(&m, BY_HEADER_FN), 1);
    let masks = m.funcs[MAIN].blocks.iter().flat_map(|b| &b.insts);
    let masks = masks.filter(|i| {
        matches!(
            i.kind,
            InstKind::BinOp(BinOp::And, _, Operand::ConstI32(0xFFFF))
        )
    });
    assert_eq!(masks.count(), 1);
}

#[test]
fn the_slots_own_stand_in_leaves_a_branch_straight_to_the_drop() {
    let mut m = module();
    let fr = frees(&m);
    let (kept, found, _) = settle(&mut m, &fr, |_| Holds::Own, &HashMap::new(), |_| true);
    assert_eq!((kept.len(), found), (0, 3));
    let main = &m.funcs[MAIN];
    // the entry block went to the first test (1); it now goes to the
    // drop (2), and the test is left empty
    assert_eq!(main.blocks[0].term, Terminator::Br(BlockId(2)));
    assert!(main.blocks[1].insts.is_empty());
    assert_eq!(m.funcs[MAIN].blocks.len(), 10);
}

#[test]
fn the_empty_blocks_tests_left_go_and_the_rest_renumber() {
    let mut m = module();
    let fr = frees(&m);
    let (_, _, emptied) = settle(&mut m, &fr, |_| Holds::Own, &HashMap::new(), |_| true);
    assert_eq!(emptied, vec![MAIN]);
    trim(&mut m, &emptied);
    let main = &m.funcs[MAIN];
    // the three tests went: entry, then drop and join per cell
    assert_eq!(main.blocks.len(), 7);
    assert_eq!(main.blocks[0].term, Terminator::Br(BlockId(1)));
    assert_eq!(main.blocks[1].term, Terminator::Br(BlockId(2)));
    let ids: Vec<u32> = main.blocks.iter().map(|b| b.id.0).collect();
    assert_eq!(ids, (0..7).collect::<Vec<_>>());
}

#[test]
fn a_function_set_aside_keeps_its_stand_ins_until_it_is_settled() {
    let mut m = module();
    let fr = frees(&m);
    let (kept, found, _) = settle(&mut m, &fr, by_sid, &HashMap::new(), |i| i != MAIN);
    assert!(kept.is_empty() && found == 0);
    assert_eq!(marks_left(&m, m.kernel(MARK_FN).unwrap()), 3);
    let (kept, ..) = settle(&mut m, &fr, |_| Holds::Any, &HashMap::new(), |i| i == MAIN);
    assert_eq!(kept.len(), 3);
    assert_eq!(marks_left(&m, m.kernel(MARK_FN).unwrap()), 0);
    assert_eq!(calls(&m, BY_HEADER_FN), 3);
    // one tag each: the class tag and the type tag in one compare
    let zero = Operand::ConstI32(0);
    let tests = m.funcs[MAIN].blocks.iter().flat_map(|b| &b.insts);
    let tests = tests.filter(|i| matches!(i.kind, InstKind::ICmp(IPred::Eq, _, z) if z == zero));
    assert_eq!(tests.count(), 3);
}

#[test]
fn a_stand_in_sharing_its_block_is_not_found() {
    let mut m = module();
    let fr = frees(&m);
    let main = &mut m.funcs[MAIN];
    let gate = BlockId(1);
    let term = std::mem::replace(&mut main.blocks[1].term, Terminator::Unreachable);
    main.append_inst(gate, InstKind::AllocaBytes(8), Type::Ptr, None);
    main.blocks[1].term = term;
    let (_, found, _) = settle(&mut m, &fr, by_sid, &HashMap::new(), |_| true);
    assert_eq!(found, 2);
    assert_eq!(marks_left(&m, m.kernel(MARK_FN).unwrap()), 1);
}

#[test]
fn an_array_of_cells_that_are_not_the_slots_own_leaves_the_leaf_kernel() {
    let mut m = module();
    let fr = frees(&m);
    settle_arrays(&mut m, &fr, |s| by_sid(s) != Holds::Own, |_| true);
    assert_eq!(calls(&m, LEAF_FN), 1);
    assert_eq!(calls(&m, HEAP_FN), 2);
}

#[test]
#[should_panic(expected = "another shape")]
fn a_stand_in_in_another_shape_is_refused() {
    let mut m = module();
    let fr = frees(&m);
    let main = &mut m.funcs[MAIN];
    main.blocks[1].term = Terminator::Br(BlockId(2));
    settle(&mut m, &fr, by_sid, &HashMap::new(), |_| true);
}

#[test]
fn a_kept_test_off_every_cycle_hands_its_cell_to_the_release_fn() {
    let mut m = module();
    let fr = frees(&m);
    let (kept, ..) = settle(&mut m, &fr, by_sid, &HashMap::new(), |_| true);
    let (wider, main) = (&kept[0], &mut m.funcs[MAIN]);
    assert!(outline::intact(main, wider) && !outline::on_cycle(main, wider.blk));
    let mut gone = vec![false; main.blocks.len()];
    outline::call_instead(main, wider, CallTarget::post_settle(HEAP_FN), &mut gone);
    assert!(gone[wider.dec.0 as usize] && !gone[wider.heap.0 as usize]);
    assert_eq!(
        main.blocks[wider.blk.0 as usize].term,
        Terminator::Br(wider.heap)
    );
    assert_eq!(
        main.blocks[wider.dec.0 as usize].term,
        Terminator::Unreachable
    );
    assert!(!outline::intact(main, wider));
    assert_eq!((calls(&m, BY_ROW_FN), calls(&m, HEAP_FN)), (0, 1));
}

#[test]
fn a_test_on_a_cycle_of_blocks_is_told_apart() {
    let mut m = module();
    let fr = frees(&m);
    let (kept, ..) = settle(&mut m, &fr, by_sid, &HashMap::new(), |_| true);
    let main = &mut m.funcs[MAIN];
    // the block that returns loops back to the entry instead
    let ret = (main.blocks.iter())
        .position(|b| matches!(b.term, Terminator::Ret(_)))
        .expect("main returns");
    main.set_term(BlockId(ret as u32), Terminator::Br(BlockId(0)));
    assert!(kept.iter().all(|g| outline::on_cycle(main, g.blk)));
}

#[test]
fn a_kept_test_follows_its_blocks_when_earlier_ones_go() {
    let gate = |func, blk, dec, heap| Gate {
        func,
        blk: BlockId(blk),
        cell: Operand::ConstI64(0),
        sid: 0,
        dec: BlockId(dec),
        heap: BlockId(heap),
    };
    let gone = u32::MAX;
    // function 0 lost blocks 1 and 2 to a removed hold piece, the test
    // in block 2 with them; function 1 kept every block
    let to = vec![0, gone, gone, 1, 2, 3, 4];
    let moved = HashMap::from([(FuncId(0), to)]);
    let mut kept = vec![gate(0, 2, 3, 4), gate(0, 4, 5, 6), gate(1, 4, 5, 6)];
    renumber(&mut kept, &moved);
    let at: Vec<_> = (kept.iter())
        .map(|g| (g.func, g.blk.0, g.dec.0, g.heap.0))
        .collect();
    assert_eq!(at, [(0, 2, 3, 4), (1, 4, 5, 6)]);
}

/// A class's release fn testing a cell of each of `sids` in turn, each
/// test as `emit_release` leaves it: the class tag load and compare,
/// branching to the walk and to a miss leg that releases the cell by
/// its row.
fn class_release_fn(m: &mut Module, sids: &[u32]) -> (FuncId, Vec<BlockId>) {
    let mut f = Function::new("__drop_X", Type::Void);
    let p = Operand::Value(f.add_param(Type::Ptr, "p"));
    let mut cur = f.add_block();
    let mut tests = Vec::new();
    for _ in sids {
        let (test, own, miss, after) = (f.add_block(), f.add_block(), f.add_block(), f.add_block());
        f.set_term(cur, Terminator::Br(test));
        let tag = InstKind::Load(Type::I32, p, crate::ssa_lower::OBJ_CLASS_TAG_OFF);
        let tag = Operand::Value(f.append_inst(test, tag, Type::I32, None));
        let hit = InstKind::ICmp(IPred::Eq, tag, Operand::ConstI32(1));
        let hit = Operand::Value(f.append_inst(test, hit, Type::Bool, None));
        f.set_term(
            test,
            Terminator::CondBr {
                cond: hit,
                then_blk: own,
                else_blk: miss,
            },
        );
        f.set_term(own, Terminator::Br(after));
        f.append_void(
            miss,
            InstKind::call(CallTarget::post_settle(BY_ROW_FN), vec![p]),
        );
        f.set_term(miss, Terminator::Br(after));
        tests.push(test);
        cur = after;
    }
    f.set_term(cur, Terminator::Ret(None));
    let fid = FuncId(m.funcs.len() as u32);
    m.funcs.push(f);
    (fid, tests)
}

#[test]
fn a_class_release_test_of_an_open_sid_reads_the_type_tag_and_misses_by_header() {
    use crate::ssa_lower_emit_drop_value::class_drop_fill::{DropHooks, Hook, Test};
    let mut m = module();
    let (fid, tests) = class_release_fn(&mut m, &[0, 1, 2]);
    // sid 2's test was proven: its branch fixed, its compare swept
    let f = &mut m.funcs[fid.0 as usize];
    f.blocks[tests[2].0 as usize].insts.clear();
    if let Terminator::CondBr { cond, .. } = &mut f.blocks[tests[2].0 as usize].term {
        *cond = Operand::ConstBool(true);
    }
    let hook = |sid: u32| Hook {
        fid,
        sid,
        test: Test::Tag,
        blk: tests[sid as usize],
    };
    let hooks = DropHooks {
        hooks: vec![hook(0), hook(1), hook(2)],
        tags: HashMap::new(),
        class_sids: Default::default(),
        names: HashMap::new(),
    };
    let mut late = Late::new(frees(&m));
    late.holds = vec![Holds::Own, Holds::Any, Holds::Any];
    assert_eq!(harden_class_drops(&mut m, &hooks, &late), [(fid, 1)]);
    let f = &m.funcs[fid.0 as usize];
    let calls = |to: FuncId| {
        let insts = f.blocks.iter().flat_map(|b| &b.insts);
        insts
            .filter(|i| matches!(&i.kind, InstKind::Call(c, _) if c.fid() == to))
            .count()
    };
    assert_eq!((calls(BY_ROW_FN), calls(BY_HEADER_FN)), (2, 1));
    let masks = |b: BlockId| {
        let insts = f.blocks[b.0 as usize].insts.iter();
        insts
            .filter(|i| {
                matches!(
                    i.kind,
                    InstKind::BinOp(BinOp::And, _, Operand::ConstI32(0xFFFF))
                )
            })
            .count()
    };
    assert_eq!(
        tests.iter().map(|b| masks(*b)).collect::<Vec<_>>(),
        [0, 1, 0]
    );
    assert_eq!(f.blocks[tests[0].0 as usize].insts.len(), 2);
}

#[test]
fn a_tag_test_behind_an_undefined_test_asks_the_type_tag_first() {
    use crate::ssa_lower_emit_drop_value::class_drop_cells::emit_is_undef;
    use crate::ssa_lower_emit_drop_value::class_drop_fill::{DropHooks, Hook, Test};
    let mut m = module();
    let mut f = Function::new("__drop_X", Type::Void);
    let p = Operand::Value(f.add_param(Type::Ptr, "p"));
    let entry = f.add_block();
    let undef = f.add_block();
    let (test, own, miss, after) = (f.add_block(), f.add_block(), f.add_block(), f.add_block());
    f.set_term(entry, Terminator::Br(undef));
    let cond = emit_is_undef(&mut f, undef, p);
    f.set_term(
        undef,
        Terminator::CondBr {
            cond,
            then_blk: after,
            else_blk: test,
        },
    );
    let tag = InstKind::Load(Type::I32, p, crate::ssa_lower::OBJ_CLASS_TAG_OFF);
    let tag = Operand::Value(f.append_inst(test, tag, Type::I32, None));
    let hit = InstKind::ICmp(IPred::Eq, tag, Operand::ConstI32(1));
    let hit = Operand::Value(f.append_inst(test, hit, Type::Bool, None));
    f.set_term(
        test,
        Terminator::CondBr {
            cond: hit,
            then_blk: own,
            else_blk: miss,
        },
    );
    f.set_term(own, Terminator::Br(after));
    f.append_void(
        miss,
        InstKind::call(CallTarget::post_settle(BY_ROW_FN), vec![p]),
    );
    f.set_term(miss, Terminator::Br(after));
    f.set_term(after, Terminator::Ret(None));
    let fid = FuncId(m.funcs.len() as u32);
    m.funcs.push(f);
    let hooks = DropHooks {
        hooks: vec![Hook {
            fid,
            sid: 0,
            test: Test::Tag,
            blk: test,
        }],
        tags: HashMap::new(),
        class_sids: Default::default(),
        names: HashMap::new(),
    };
    let mut late = Late::new(frees(&m));
    late.holds = vec![Holds::Any];
    assert_eq!(harden_class_drops(&mut m, &hooks, &late), [(fid, 0)]);
    let f = &m.funcs[fid.0 as usize];
    let last = BlockId(f.blocks.len() as u32 - 1);
    let kinds = |b: BlockId| {
        let insts = f.blocks[b.0 as usize].insts.iter();
        insts.map(|i| &i.kind).collect::<Vec<_>>()
    };
    let obj = torajs_abi::Tag::Obj as i32;
    assert!(matches!(
        kinds(undef)[..],
        [
            InstKind::Load(Type::I32, q, 4),
            InstKind::BinOp(BinOp::And, _, Operand::ConstI32(0xFFFF)),
            InstKind::ICmp(IPred::Eq, _, Operand::ConstI32(k)),
        ] if *q == p && *k == obj
    ));
    assert!(matches!(
        f.blocks[undef.0 as usize].term,
        Terminator::CondBr { then_blk, else_blk, .. } if then_blk == test && else_blk == last
    ));
    assert!(matches!(
        kinds(last)[..],
        [InstKind::GlobalRef(_), InstKind::ICmp(..)]
    ));
    assert!(matches!(
        f.blocks[last.0 as usize].term,
        Terminator::CondBr { then_blk, else_blk, .. } if then_blk == after && else_blk == miss
    ));
    assert_eq!(f.blocks[test.0 as usize].insts.len(), 2);
    assert!(matches!(
        &f.blocks[miss.0 as usize].insts[0].kind,
        InstKind::Call(c, _) if c.fid() == BY_HEADER_FN
    ));
}
