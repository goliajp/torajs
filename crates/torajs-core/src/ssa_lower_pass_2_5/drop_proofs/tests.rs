//! Hand-built modules: which uses of a cell expose its layout, and
//! which functions run only through a class method row, whether the
//! undefined sentinel can reach an own-sid field, and whether a cell
//! can be buffered as a cycle root.

use super::acyclic::unbuffered;
use super::asleep::row_only;
use super::exposed::exposed_sids;
use super::inline::{Ask, sites, skip_unbagged};
use super::undef::Shared;
use super::undef::own_fields_defined;
use crate::ast::PropKey;
use crate::ssa::{
    ArrId, BinOp, BlockId, ClassLayoutMeta, FuncId, Function, IPred, InstKind, MethodMetaSpec,
    Module, Operand, StructId, Terminator, Type,
};
use crate::ssa::{GlobalTarget, RuntimeStatic};

fn call_to(f: FuncId, args: Vec<Operand>) -> InstKind {
    InstKind::call(crate::ssa::CallTarget::post_settle(f), args)
}

/// Layout 0 `{left: 0}` (a tree), layout 1 `{held: 0}` (a container of
/// one). Func 0 releases a cell, func 1 takes a pointer and reads it.
fn module() -> Module {
    let mut m = Module {
        struct_layouts: vec![
            vec![(PropKey::from("left"), Type::Obj(StructId(0)))],
            vec![(PropKey::from("held"), Type::Obj(StructId(0)))],
        ],
        ..Default::default()
    };
    for name in ["__torajs_obj_drop_sized", "__torajs_reads_ptr"] {
        let mut f = Function::new(name, Type::Void);
        f.add_param(Type::Ptr, "p");
        m.funcs.push(f);
    }
    m
}

const DROP: FuncId = FuncId(0);
const READS: FuncId = FuncId(1);

fn func(m: &mut Module, name: &str, ret: Type, build: impl FnOnce(&mut Function, BlockId)) {
    let mut f = Function::new(name, ret);
    let entry = f.add_block();
    build(&mut f, entry);
    if f.blocks[entry.0 as usize].term == Terminator::Unreachable {
        f.set_term(entry, Terminator::Ret(None));
    }
    m.funcs.push(f);
}

fn cell(f: &mut Function, b: BlockId, sid: u32) -> Operand {
    Operand::Value(f.append_inst(b, InstKind::AllocaBytes(32), Type::Obj(StructId(sid)), None))
}

fn exposed(m: &Module) -> Vec<bool> {
    exposed_sids(m, &vec![false; m.funcs.len()])
}

#[test]
fn typed_uses_keep_a_cell_to_typed_code() {
    let mut m = module();
    func(&mut m, "main", Type::Void, |f, b| {
        let c = cell(f, b, 0);
        let d = cell(f, b, 1);
        f.append_void(b, InstKind::Store(c, d, 32));
        let l = f.append_inst(
            b,
            InstKind::Load(Type::Obj(StructId(0)), c, 32),
            Type::Obj(StructId(0)),
            None,
        );
        f.append_inst(
            b,
            InstKind::ICmp(IPred::Eq, Operand::Value(l), c),
            Type::Bool,
            None,
        );
        f.append_void(b, InstKind::RcInc(c));
        f.append_void(b, call_to(DROP, vec![c]));
    });
    assert_eq!(exposed(&m), vec![false, false]);
}

#[test]
fn boxing_or_a_reading_entry_exposes_the_layout() {
    for boxed in [true, false] {
        let mut m = module();
        func(&mut m, "main", Type::Void, |f, b| {
            let c = cell(f, b, 0);
            if boxed {
                f.append_inst(b, InstKind::BoxAny(4, c), Type::Any, None);
            } else {
                f.append_void(b, call_to(READS, vec![c]));
            }
        });
        assert_eq!(exposed(&m), vec![true, false], "boxed: {boxed}");
    }
}

#[test]
fn a_crossed_container_exposes_what_it_holds() {
    let mut m = module();
    func(&mut m, "main", Type::Void, |f, b| {
        let d = cell(f, b, 1);
        f.append_inst(b, InstKind::BoxAny(4, d), Type::Any, None);
    });
    assert_eq!(exposed(&m), vec![true, true]);
}

#[test]
fn returned_as_another_type_or_passed_to_one_exposes() {
    let mut m = module();
    func(&mut m, "takes_any", Type::Void, |f, _| {
        f.add_param(Type::Any, "v");
    });
    func(&mut m, "as_ptr", Type::Ptr, |f, b| {
        let c = cell(f, b, 0);
        f.set_term(b, Terminator::Ret(Some(c)));
    });
    assert_eq!(exposed(&m), vec![true, false]);
    let mut m = module();
    func(&mut m, "takes_ptr", Type::Void, |f, _| {
        f.add_param(Type::Ptr, "p");
    });
    func(&mut m, "main", Type::Void, |f, b| {
        let c = cell(f, b, 1);
        f.append_void(b, call_to(FuncId(2), vec![c]));
    });
    assert_eq!(exposed(&m), vec![true, true]);
}

#[test]
fn cutting_an_array_of_cells_keeps_its_layout() {
    for (entry, kept) in [
        ("__torajs_arr_set_length_any", true),
        ("__torajs_arr_delete_tail_guard", true),
        ("__torajs_arr_sort", false),
    ] {
        let mut m = module();
        m.arr_layouts = vec![Type::Obj(StructId(0))].into();
        let mut e = Function::new(entry, Type::Void);
        e.add_param(Type::Ptr, "arr");
        m.funcs.push(e);
        func(&mut m, "main", Type::Void, |f, b| {
            let a = f.append_inst(b, InstKind::AllocaBytes(32), Type::Arr(ArrId(0)), None);
            f.append_void(b, call_to(FuncId(2), vec![Operand::Value(a)]));
        });
        assert_eq!(exposed(&m), vec![!kept, false], "{entry}");
    }
}

#[test]
fn a_skipped_function_exposes_nothing() {
    let mut m = module();
    func(&mut m, "main", Type::Void, |f, b| {
        let c = cell(f, b, 0);
        f.append_inst(b, InstKind::BoxAny(4, c), Type::Any, None);
    });
    let mut skip = vec![false; m.funcs.len()];
    skip[2] = true;
    assert_eq!(exposed_sids(&m, &skip), vec![false, false]);
}

/// A class row holding `adapter` (and the twin's adapter `twin`).
fn row(adapter: u32, twin: Option<u32>) -> ClassLayoutMeta {
    ClassLayoutMeta {
        class_name: "C".into(),
        shown: None,
        child_offsets: Vec::new(),
        field_metadata: Vec::new(),
        is_named: true,
        is_generic: false,
        methods: vec![MethodMetaSpec {
            name: PropKey::from("m"),
            adapter_fid: FuncId(adapter),
            this_free: false,
            twin_adapter_fid: twin.map(FuncId),
            twin_primary: false,
            declared_here: true,
            touches_private: false,
        }],
    }
}

#[test]
fn what_only_a_method_row_enters_is_asleep() {
    let mut m = module();
    // 2 main, 3 the mono method, 4 its adapter, 5 the twin's adapter,
    // 6 the twin, 7 a helper only the twin calls
    func(&mut m, "main", Type::Void, |f, b| {
        f.append_void(b, call_to(FuncId(3), vec![]));
    });
    func(&mut m, "__cm_C__m", Type::Void, |_, _| {});
    func(&mut m, "__boxed___cm_C__m", Type::Any, |f, b| {
        f.append_void(b, call_to(FuncId(3), vec![]));
    });
    func(&mut m, "__boxed___cmany_C__m", Type::Any, |f, b| {
        f.append_void(b, call_to(FuncId(6), vec![]));
    });
    func(&mut m, "__cmany_C__m", Type::Any, |f, b| {
        f.append_void(b, call_to(FuncId(7), vec![]));
    });
    func(&mut m, "helper", Type::Void, |_, _| {});
    m.class_layouts.push(row(4, Some(5)));
    let asleep = row_only(&m, &[]);
    assert_eq!(
        asleep,
        vec![false, false, false, false, true, true, true, true]
    );
    // a woken row enters its adapters and what they call
    let woken = row_only(&m, &[true]);
    assert_eq!(&woken[4..8], &[false; 4]);
    // an instruction that takes the adapter's address wakes it
    func(&mut m, "reify", Type::Void, |f, b| {
        f.append_inst(b, InstKind::BoxedEntryAddr(FuncId(5)), Type::Ptr, None);
    });
    let asleep = row_only(&m, &[]);
    assert_eq!(&asleep[4..8], &[true, false, false, false]);
}

/// What `mk(l)` (a fresh cell of layout 0 whose `left` is `l`) is
/// called with from `main`, built by `arg` from a fresh cell.
fn undef_case(arg: impl FnOnce(&mut Function, BlockId, Operand) -> Operand) -> bool {
    let mut m = module();
    let mut alloc = Function::new("__torajs_obj_alloc", Type::Ptr);
    alloc.add_param(Type::I64, "n");
    m.funcs.push(alloc);
    let own = Type::Obj(StructId(0));
    func(&mut m, "mk", own, |f, b| {
        let l = Operand::Value(f.add_param(own, "l"));
        let size = vec![Operand::ConstI64(40)];
        let c = f.append_inst(b, call_to(FuncId(2), size), own, None);
        f.append_void(b, InstKind::Store(l, Operand::Value(c), 32));
        f.set_term(b, Terminator::Ret(Some(Operand::Value(c))));
    });
    func(&mut m, "main", Type::Void, |f, b| {
        let null = vec![Operand::ConstPtrNull];
        let fresh = f.append_inst(b, call_to(FuncId(3), null), own, None);
        let a = arg(f, b, Operand::Value(fresh));
        f.append_inst(b, call_to(FuncId(3), vec![a]), own, None);
    });
    let skip = vec![false; m.funcs.len()];
    own_fields_defined(&m, &Shared::new(&m, &skip), 0)
}

fn sentinel(f: &mut Function, b: BlockId) -> Operand {
    let g = InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::UndefCell));
    Operand::Value(f.append_inst(b, g, Type::Ptr, None))
}

fn through_slot(f: &mut Function, b: BlockId, v: Operand) -> Operand {
    let own = Type::Obj(StructId(0));
    let slot = Operand::Value(f.append_inst(b, InstKind::Alloca(own), Type::Ptr, None));
    f.append_void(b, InstKind::Store(v, slot, 0));
    Operand::Value(f.append_inst(b, InstKind::Load(own, slot, 0), own, None))
}

#[test]
fn a_fresh_cell_or_a_field_read_keeps_the_field_clear() {
    let own = Type::Obj(StructId(0));
    assert!(undef_case(|_, _, fresh| fresh));
    assert!(undef_case(through_slot));
    assert!(undef_case(|f, b, fresh| {
        Operand::Value(f.append_inst(b, InstKind::Load(own, fresh, 32), own, None))
    }));
}

#[test]
fn the_sentinel_reaches_the_field_by_any_path() {
    let own = Type::Obj(StructId(0));
    assert!(!undef_case(|f, b, _| sentinel(f, b)));
    assert!(!undef_case(|f, b, _| {
        let s = sentinel(f, b);
        through_slot(f, b, s)
    }));
    assert!(!undef_case(|f, b, fresh| {
        let s = sentinel(f, b);
        let c = f.append_inst(b, InstKind::ICmp(IPred::Eq, fresh, s), Type::Bool, None);
        let pick = InstKind::Select(own, Operand::Value(c), fresh, s);
        Operand::Value(f.append_inst(b, pick, own, None))
    }));
}

/// Layout 0 `{left: 0}`; `holder` adds layout 1 `{held: 0}`. Func 0
/// allocates, func 1 is the cycle buffer, func 2 `init(this, l)` writes
/// `this.left = l` (and `this.left = this` when `self_edge`), func 3
/// `mk(l)` allocates a cell and calls `init` on it, `main` is built by
/// `body` from a call of `mk` and one of `init`.
fn acyclic_case(
    holder: bool,
    self_edge: bool,
    body: impl FnOnce(&mut Function, BlockId, &dyn Fn(&mut Function, Operand) -> Operand),
) -> bool {
    let own = Type::Obj(StructId(0));
    let mut m = Module {
        struct_layouts: vec![vec![(PropKey::from("left"), own)]],
        ..Default::default()
    };
    if holder {
        m.struct_layouts.push(vec![(PropKey::from("held"), own)]);
    }
    let mut alloc = Function::new("__torajs_obj_alloc", Type::Ptr);
    alloc.add_param(Type::I64, "n");
    m.funcs.push(alloc);
    let mut buffer = Function::new("__torajs_cycle_buffer", Type::Void);
    buffer.add_param(Type::Ptr, "p");
    m.funcs.push(buffer);
    func(&mut m, "init", Type::Void, |f, b| {
        let this = Operand::Value(f.add_param(own, "this"));
        let l = Operand::Value(f.add_param(own, "l"));
        f.append_void(b, InstKind::Store(l, this, 32));
        if self_edge {
            f.append_void(b, InstKind::Store(this, this, 32));
        }
    });
    func(&mut m, "mk", own, |f, b| {
        let l = Operand::Value(f.add_param(own, "l"));
        let size = vec![Operand::ConstI64(40)];
        let c = Operand::Value(f.append_inst(b, call_to(FuncId(0), size), own, None));
        f.append_void(b, InstKind::Store(Operand::ConstPtrNull, c, 32));
        f.append_void(b, call_to(FuncId(2), vec![c, l]));
        f.set_term(b, Terminator::Ret(Some(c)));
    });
    func(&mut m, "main", Type::Void, |f, b| {
        let mk = |f: &mut Function, l: Operand| {
            Operand::Value(f.append_inst(b, call_to(FuncId(3), vec![l]), own, None))
        };
        body(f, b, &mk);
    });
    let skip = vec![false; m.funcs.len()];
    unbuffered(&m, &Shared::new(&m, &skip), &Default::default(), 0)
}

#[test]
fn a_tree_built_bottom_up_is_unbuffered() {
    assert!(acyclic_case(false, false, |f, _, mk| {
        let leaf = mk(f, Operand::ConstPtrNull);
        mk(f, leaf);
    }));
}

#[test]
fn a_cycle_or_a_road_to_the_buffer_keeps_the_buffer() {
    let tree = |f: &mut Function, mk: &dyn Fn(&mut Function, Operand) -> Operand| {
        let leaf = mk(f, Operand::ConstPtrNull);
        (leaf, mk(f, leaf))
    };
    // a published cell's field written again
    assert!(!acyclic_case(false, false, |f, b, mk| {
        let (leaf, root) = tree(f, mk);
        f.append_void(b, InstKind::Store(root, leaf, 32));
    }));
    // the constructor called on a published cell
    assert!(!acyclic_case(false, false, |f, b, mk| {
        let (leaf, root) = tree(f, mk);
        f.append_void(b, call_to(FuncId(2), vec![leaf, root]));
    }));
    // a cell that points at itself
    assert!(!acyclic_case(false, true, |f, _, mk| {
        tree(f, mk);
    }));
    // another layout holds the sid
    assert!(!acyclic_case(true, false, |f, _, mk| {
        tree(f, mk);
    }));
    // a runtime entry that can buffer it
    assert!(!acyclic_case(false, false, |f, b, mk| {
        let (_, root) = tree(f, mk);
        f.append_void(b, call_to(FuncId(1), vec![root]));
    }));
}

/// A dying cell's inline tail: the bag test, its one-call leg, the
/// buffer-flag test and its deferral, the flag test's block holding a
/// call too when `extra`. Answers the module, the bag test's block and
/// the free leg.
fn inline_tail(extra: bool) -> (Module, BlockId, BlockId) {
    let mut m = module();
    let mut seam = Function::new("__torajs_obj_props_drop_slow", Type::Void);
    seam.add_param(Type::Ptr, "p");
    m.funcs.push(seam);
    let mut blocks = (BlockId(0), BlockId(0));
    func(&mut m, "main", Type::Void, |f, b| {
        let c = cell(f, b, 1);
        let [leg, test, defer, free, after] = [(); 5].map(|_| f.add_block());
        let bag = f.append_inst(b, InstKind::Load(Type::Ptr, c, 24), Type::Ptr, None);
        let has = f.append_inst(
            b,
            InstKind::ICmp(IPred::Ne, Operand::Value(bag), Operand::ConstPtrNull),
            Type::Bool,
            None,
        );
        let cond = Operand::Value(has);
        f.set_term(
            b,
            Terminator::CondBr {
                cond,
                then_blk: leg,
                else_blk: test,
            },
        );
        f.append_void(leg, call_to(FuncId(2), vec![c]));
        f.set_term(leg, Terminator::Br(test));
        if extra {
            f.append_void(test, call_to(READS, vec![c]));
        }
        let word = f.append_inst(test, InstKind::Load(Type::I32, c, 4), Type::I32, None);
        let flag = Operand::ConstI32(((torajs_abi::FLAG_BUFFERED as u32) << 16) as i32);
        let and = InstKind::BinOp(BinOp::And, Operand::Value(word), flag);
        let bit = f.append_inst(test, and, Type::I32, None);
        let ne = InstKind::ICmp(IPred::Ne, Operand::Value(bit), Operand::ConstI32(0));
        let cond = Operand::Value(f.append_inst(test, ne, Type::Bool, None));
        f.set_term(
            test,
            Terminator::CondBr {
                cond,
                then_blk: defer,
                else_blk: free,
            },
        );
        let black = Operand::ConstI32(!((torajs_abi::COLOR_MASK as u32) << 16) as i32);
        let and = InstKind::BinOp(BinOp::And, Operand::Value(word), black);
        let w = f.append_inst(defer, and, Type::I32, None);
        f.append_void(defer, InstKind::Store(Operand::Value(w), c, 4));
        f.set_term(defer, Terminator::Br(after));
        f.append_void(free, call_to(DROP, vec![c]));
        f.set_term(free, Terminator::Br(after));
        f.set_term(after, Terminator::Ret(None));
        blocks = (b, free);
    });
    (m, blocks.0, blocks.1)
}

#[test]
fn a_bagless_leaf_cell_skips_the_buffer_flag_test() {
    let else_of =
        |m: &Module, b: BlockId| match &m.funcs[m.funcs.len() - 1].blocks[b.0 as usize].term {
            Terminator::CondBr { else_blk, .. } => *else_blk,
            _ => unreachable!(),
        };
    let (mut m, bag_test, free) = inline_tail(false);
    let found = sites(&m);
    let asked: Vec<_> = found.iter().map(|s| (s.sid, s.ask)).collect();
    assert_eq!(asked, [(1, Ask::Runtime), (1, Ask::Buffered)]);
    let test = else_of(&m, bag_test);
    // a sid some cell of which may be buffered without a bag keeps the test
    assert_eq!(skip_unbagged(&mut m, &found, |_| false), 0);
    assert_eq!(else_of(&m, bag_test), test);
    assert_eq!(skip_unbagged(&mut m, &found, |_| true), 1);
    assert_eq!(else_of(&m, bag_test), free);
}

#[test]
fn a_flag_test_block_doing_more_keeps_its_road() {
    let (mut m, bag_test, _) = inline_tail(true);
    let found = sites(&m);
    let term = |m: &Module| {
        m.funcs[m.funcs.len() - 1].blocks[bag_test.0 as usize]
            .term
            .clone()
    };
    let before = term(&m);
    assert_eq!(skip_unbagged(&mut m, &found, |_| true), 0);
    assert_eq!(term(&m), before);
}

#[test]
fn a_cell_read_back_from_any_offset_of_a_slot_may_be_private() {
    // `c.left = c` through a slot written and read at offset 8
    assert!(!acyclic_case(false, false, |f, b, _| {
        let own = Type::Obj(StructId(0));
        let size = vec![Operand::ConstI64(40)];
        let c = Operand::Value(f.append_inst(b, call_to(FuncId(0), size), own, None));
        let slot = Operand::Value(f.append_inst(b, InstKind::Alloca(own), Type::Ptr, None));
        f.append_void(b, InstKind::Store(c, slot, 8));
        let l = Operand::Value(f.append_inst(b, InstKind::Load(own, slot, 8), own, None));
        f.append_void(b, InstKind::Store(l, c, 32));
    }));
}
