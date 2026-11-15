//! Hand-built layouts and modules: what a slot holds, and what each
//! verdict leaves of a test.

use super::*;
use crate::ssa::BinOp;
use crate::ssa_lower_emit_drop_value::leaf_arr::LEAF_OBJS;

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
// the sized frees and their twins: no call of them in `module`
const NONE_FN: FuncId = FuncId(u32::MAX);
const FREES: Frees = Frees {
    by_header: BY_HEADER_FN,
    by_row: BY_ROW_FN,
    sized: NONE_FN,
    by_cell: NONE_FN,
    leaf: LEAF_FN,
    leaf_by_cell: NONE_FN,
    arr_heap: HEAP_FN,
};

/// Three layouts; `main` drops a cell of each behind an unsettled test
/// and releases an array of each through the leaf kernel.
fn module() -> Module {
    let mut m = Module {
        struct_layouts: vec![layout(&[("n", Type::I64)]); 3],
        ..Default::default()
    };
    let (by_header, by_row) = ("__torajs_value_drop_heap", "__torajs_obj_drop_rc");
    for name in [by_header, by_row, LEAF_OBJS, arrays::ARR_DROP_HEAP] {
        let mut f = Function::new(name, Type::Void);
        f.add_param(Type::Ptr, "p");
        m.funcs.push(f);
    }
    let mut f = Function::new("main", Type::Void);
    let mut cur = f.add_block();
    for sid in 0..3u32 {
        let ty = Type::Obj(StructId(sid));
        let cell = Operand::Value(f.append_inst(cur, InstKind::AllocaBytes(40), ty, None));
        let (gate, dec, heap, after) = (f.add_block(), f.add_block(), f.add_block(), f.add_block());
        f.set_term(cur, Terminator::Br(gate));
        let load = InstKind::Load(Type::I32, cell, OBJ_CLASS_TAG_OFF);
        let tag = Operand::Value(f.append_inst(gate, load, Type::I32, None));
        let cmp = InstKind::ICmp(IPred::Eq, tag, Operand::ConstI32(UNSETTLED_TAG));
        let cond = Operand::Value(f.append_inst(gate, cmp, Type::Bool, None));
        f.set_term(
            gate,
            Terminator::CondBr {
                cond,
                then_blk: dec,
                else_blk: heap,
            },
        );
        f.append_void(heap, InstKind::Call(BY_HEADER_FN, vec![cell]));
        f.set_term(heap, Terminator::Br(after));
        f.set_term(dec, Terminator::Br(after));
        let arr = Operand::Value(f.append_inst(after, InstKind::AllocaBytes(40), Type::Ptr, None));
        let args = vec![arr, Operand::ConstI64(40), Operand::ConstI64(sid as i64)];
        f.append_void(after, InstKind::Call(LEAF_FN, args));
        cur = after;
    }
    f.set_term(cur, Terminator::Ret(None));
    m.funcs.push(f);
    m
}

fn by_sid(sid: u32) -> Holds {
    [Holds::Own, Holds::Wider, Holds::Any][sid as usize]
}

fn calls(m: &Module, fid: FuncId) -> usize {
    let insts = m.funcs[4].blocks.iter().flat_map(|b| &b.insts);
    insts
        .filter(|i| matches!(&i.kind, InstKind::Call(f, _) if *f == fid))
        .count()
}

/// Compares against [`UNSETTLED_TAG`] left anywhere in the module.
fn unsettled(m: &Module) -> usize {
    let insts = m
        .funcs
        .iter()
        .flat_map(|f| &f.blocks)
        .flat_map(|b| &b.insts);
    insts
        .filter(
            |i| matches!(i.kind, InstKind::ICmp(_, _, Operand::ConstI32(t)) if t == UNSETTLED_TAG),
        )
        .count()
}

#[test]
fn each_verdict_settles_its_test_and_none_is_left_unsettled() {
    let mut m = module();
    assert_eq!(unsettled(&m), 3);
    let tags = HashMap::from([(1, vec![7]), (2, vec![8, 9])]);
    assert_eq!(settle(&mut m, &FREES, by_sid, &tags, |_| true).len(), 2);
    assert_eq!(unsettled(&m), 0);
    // own: no release but the walk's; wider: by row; any: by header
    assert_eq!(calls(&m, BY_ROW_FN), 1);
    assert_eq!(calls(&m, BY_HEADER_FN), 1);
    let masks = m.funcs[4].blocks.iter().flat_map(|b| &b.insts);
    let masks = masks.filter(|i| {
        matches!(
            i.kind,
            InstKind::BinOp(BinOp::And, _, Operand::ConstI32(0xFFFF))
        )
    });
    assert_eq!(masks.count(), 1);
}

#[test]
fn a_function_set_aside_keeps_its_tests_until_it_is_settled() {
    let mut m = module();
    assert!(settle(&mut m, &FREES, by_sid, &HashMap::new(), |i| i != 4).is_empty());
    assert_eq!(unsettled(&m), 3);
    assert_eq!(
        settle(&mut m, &FREES, |_| Holds::Any, &HashMap::new(), |i| i == 4).len(),
        3
    );
    assert_eq!(unsettled(&m), 0);
    assert_eq!(calls(&m, BY_HEADER_FN), 3);
    // one tag each: the class tag and the type tag in one compare
    let zero = Operand::ConstI32(0);
    let tests = m.funcs[4].blocks.iter().flat_map(|b| &b.insts);
    let tests = tests.filter(|i| matches!(i.kind, InstKind::ICmp(IPred::Eq, _, z) if z == zero));
    assert_eq!(tests.count(), 3);
}

#[test]
fn an_array_of_cells_that_are_not_the_slots_own_leaves_the_leaf_kernel() {
    let mut m = module();
    settle_arrays(&mut m, &FREES, |s| by_sid(s) != Holds::Own, |_| true);
    assert_eq!(calls(&m, LEAF_FN), 1);
    assert_eq!(calls(&m, HEAP_FN), 2);
}

#[test]
#[should_panic(expected = "another shape")]
fn a_test_in_another_shape_is_refused() {
    let mut m = module();
    let main = &mut m.funcs[4];
    let heap = (main.blocks.iter())
        .position(|b| matches!(b.insts.as_slice(), [c] if matches!(c.kind, InstKind::Call(f, _) if f == BY_HEADER_FN)))
        .expect("a miss leg");
    main.blocks[heap].insts.clear();
    settle(&mut m, &FREES, by_sid, &HashMap::new(), |_| true);
}

#[test]
fn a_kept_test_off_every_cycle_hands_its_cell_to_the_release_fn() {
    let mut m = module();
    let kept = settle(&mut m, &FREES, by_sid, &HashMap::new(), |_| true);
    let (wider, main) = (&kept[0], &mut m.funcs[4]);
    assert!(outline::intact(main, wider) && !outline::on_cycle(main, wider.blk));
    let mut gone = vec![false; main.blocks.len()];
    outline::call_instead(main, wider, HEAP_FN, &mut gone);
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
    let kept = settle(&mut m, &FREES, by_sid, &HashMap::new(), |_| true);
    let main = &mut m.funcs[4];
    // the last block loops back to the entry
    let last = BlockId(main.blocks.len() as u32 - 1);
    main.set_term(last, Terminator::Br(BlockId(0)));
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
