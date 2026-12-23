//! A list of units: a name two of them define, a reference by name
//! into another unit or to a `__vd_` declaration, and each unit's rows
//! at its own slots.

use std::collections::{HashMap, HashSet};

use torajs_core::ssa::{FuncId, Function, InstKind, Module, StringId, StringLiteral, Type};
use torajs_link::format::{Elf64, MachO, ObjectFormat, Pe};
use torajs_link::link_config::LinkFn;
use torajs_link::symbol::lt::{CallTarget, RelocKind};
use torajs_link::symbol::{ProgramName as LinkName, program_symbol};
use torajs_unit as fmt;
use torajs_unit::UnitView;

use super::super::by_name::{ByName, Lands, PlaceError, by_name, lookup, unowned};
use super::super::convert::At;
use super::super::reach::{declared, owners, reached};
use super::super::strings::Strings;
use super::super::{Placed, Slot, place, reloc, unit_cells_private};
use super::{f, r, sample};
use crate::class_cells::CELLS_ESCAPE;
use crate::link_facts;

const HELPER: &str = "__tm.error.76d2739757769147.helper";

/// A unit compiled against [`sample`]: `__new_S` calls the sample's
/// `__new_B` by name, addresses its own data global and calls its own
/// helper, of the sample's helper's name and another body.
fn dependent() -> fmt::Unit {
    use fmt::RelocKind::*;
    use fmt::RelocTarget::*;
    let mut unit = sample();
    unit.name = "streams".into();
    unit.deps = vec!["error".into()];
    unit.strings = Vec::new();
    unit.init = 1;
    let mut helper = f(HELPER, Vec::new());
    helper.code = vec![1; 8];
    unit.functions = vec![
        f(
            "__new_S",
            vec![
                r(
                    0,
                    CallSite,
                    Program(fmt::ProgramName::LinkedUnit("__new_B".into())),
                ),
                r(4, PageOff12, Data(0)),
                r(8, CallSite, Func(2)),
            ],
        ),
        f("__tmr.streams.0000000000000000.init", Vec::new()),
        helper,
    ];
    unit
}

/// A reference to the `__vd_` declaration `name`.
fn to_vd(kind: fmt::RelocKind, name: &str) -> fmt::RelocRow<'_> {
    fmt::RelocRow {
        offset: 0,
        kind,
        target: fmt::RelocTargetRef::Program(fmt::ProgramName::VdDecl(name)),
    }
}

/// A reference to a `__vd_` declaration no call of the program binds.
#[test]
fn an_unbound_vd_declaration_is_a_place_error() {
    let bytes = sample().write();
    let view = UnitView::parse(&bytes).expect("the sample parses");
    let by_name = ByName::from([("__vd_x", Lands::Unbound)]);
    let at = At {
        view: &view,
        unit: 0,
        slots: &[None; 4],
        by_name: &by_name,
    };
    let mut strings = Strings::of(&Module::default());
    for kind in [fmt::RelocKind::CallSite, fmt::RelocKind::PageOff12] {
        assert_eq!(
            reloc::<MachO>(&at, &mut strings, to_vd(kind, "__vd_x")).err(),
            Some(PlaceError::unbound("__vd_x")),
            "{kind:?}"
        );
    }
}

#[test]
fn a_vd_declaration_lands_on_its_bound_body() {
    let table = lookup(
        [("__vd_A__m", 4), ("__vd_A__n", 5)].into_iter(),
        &[(FuncId(4), FuncId(9))],
        &HashSet::new(),
        &HashMap::new(),
        [("helper", 12)].into_iter(),
    );
    assert_eq!(
        table,
        [
            ("__vd_A__m", Lands::Slot(9)),
            ("__vd_A__n", Lands::Unbound),
            ("helper", Lands::Slot(12)),
        ]
        .into()
    );
}

/// The program declares `__new_A`, which the sample defines, and
/// `__new_Z`, which no unit does.
#[test]
fn a_declaration_no_unit_fills_has_no_place_by_name() {
    let module = Module {
        funcs: ["__new_A", "__new_Z"]
            .map(|name| Function::new(name, Type::Void))
            .into(),
        unit_code: vec![FuncId(0), FuncId(1)],
        ..Module::default()
    };
    let bytes = sample().write();
    let owners = owners(&[UnitView::parse(&bytes).expect("the sample parses")]);
    assert_eq!(
        by_name(&module, &owners, &[vec![Some(0), Some(2), None, None]]),
        [("__new_A", Lands::Slot(0)), (HELPER, Lands::Slot(2))].into()
    );
}

#[test]
fn a_vd_declaration_bound_to_an_unfilled_one_has_no_place_by_name() {
    let table = lookup(
        [("__vd_A__m", 4), ("__vd_A__n", 5)].into_iter(),
        &[(FuncId(4), FuncId(9)), (FuncId(5), FuncId(10))],
        &[10].into(),
        &HashMap::new(),
        std::iter::empty(),
    );
    assert_eq!(table, [("__vd_A__m", Lands::Slot(9))].into());
}

/// The functions are, in order, a unit's that the sample defines, a
/// unit's that no unit defines, an external one that is not a runtime
/// one, and one with a body.
#[test]
fn declarations_without_a_unit_owner_are_told_apart() {
    let mut module = Module {
        funcs: ["__new_A", "__new_Z", "puts", "main"]
            .map(|name| Function::new(name, Type::Void))
            .into(),
        unit_code: vec![FuncId(0), FuncId(1)],
        ..Module::default()
    };
    module.funcs[3].add_block();
    assert!(!module.funcs[2].origin.is_kernel());
    let bytes = sample().write();
    let owners = owners(&[UnitView::parse(&bytes).expect("the sample parses")]);
    let (unfilled, external) = unowned(&module, &owners);
    assert_eq!(unfilled, [1].into());
    assert_eq!(external, [(2, "puts")].into());
}

/// The body is a declaration of a runtime function: its slot has no
/// code, so its address is the symbol the program's own code takes.
#[test]
fn a_vd_declaration_bound_to_a_runtime_one_lands_on_its_c_symbol() {
    let by_name = lookup(
        [("__vd_A__m", 4)].into_iter(),
        &[(FuncId(4), FuncId(9))],
        &HashSet::new(),
        &[(9, "__torajs_x")].into(),
        std::iter::empty(),
    );
    let lands = Lands::External {
        slot: 9,
        c_name: "__torajs_x",
    };
    assert_eq!(by_name, [("__vd_A__m", lands)].into());
    check_external_lands::<MachO>(&by_name, "___torajs_x");
    check_external_lands::<Elf64>(&by_name, "__torajs_x");
    check_external_lands::<Pe>(&by_name, "__torajs_x");
}

/// In the format `F`, a call of `__vd_A__m` names slot 9 and its
/// address is the symbol spelled `address`.
fn check_external_lands<F: ObjectFormat>(by_name: &ByName, address: &str) {
    let bytes = sample().write();
    let at = At {
        view: &UnitView::parse(&bytes).expect("the sample parses"),
        unit: 0,
        slots: &[None; 4],
        by_name,
    };
    let mut strings = Strings::of(&Module::default());
    let mut lands_at = |kind| {
        let r = reloc::<F>(&at, &mut strings, to_vd(kind, "__vd_A__m"));
        r.unwrap().kind
    };
    let call = RelocKind::CallSite {
        target: CallTarget::Func(FuncId(9)),
    };
    let called = lands_at(fmt::RelocKind::CallSite);
    assert_eq!(format!("{called:?}"), format!("{call:?}"));
    let RelocKind::PageOff12 { target_sym } = lands_at(fmt::RelocKind::PageOff12) else {
        panic!("the reference keeps its kind");
    };
    assert_eq!(target_sym.spelled(), address);
}

#[test]
fn a_dependent_s_reference_by_name_reaches_the_owner_s_function() {
    let bytes = [sample().write(), dependent().write()];
    let views = [&bytes[0], &bytes[1]].map(|b| UnitView::parse(b).expect("the unit parses"));
    let owners = owners(&views);
    let from = |name| reached(&views, &HashMap::from([(name, 0)]), &owners);
    assert_eq!(
        from("__new_S"),
        [vec![false, true, true, false], vec![true, false, true]]
    );
    assert_eq!(
        from("__new_A"),
        [vec![true, true, false, false], vec![false; 3]]
    );
    assert_eq!(owners[HELPER], (0, 1));
}

/// The judgment facts of a unit whose function `at` spells a string
/// and whose functions before it have none.
fn spells_a_string_at(at: usize) -> fmt::ScanFact {
    let mut module = Module::default();
    module.strings.push(StringLiteral::encode_from_str("cause"));
    (module.funcs).resize_with(at, || Function::new("empty", Type::Void));
    let mut func = Function::new("spells", Type::Void);
    let block = func.add_block();
    func.append_inst(block, InstKind::StaticStrRef(StringId(0)), Type::Str, None);
    module.funcs.push(func);
    let funcs: Vec<_> = (0..=at as u32).map(FuncId).collect();
    fmt::ScanFact {
        name: link_facts::FACT.into(),
        data: link_facts::encode(&module, &funcs).unwrap(),
    }
}

/// `unit` as the program `module` links it: its function `fills` takes
/// nothing and returns nothing, its function `spells` has judgment
/// facts, and class cells leave their inits in its function 0 or none.
fn linkable(
    mut unit: fmt::Unit,
    module: &Module,
    fills: u32,
    spells: usize,
    cells_escape: bool,
) -> fmt::Unit {
    unit.target_facts = format!("{:?}", module.target).into_bytes();
    unit.types = vec![format!("{:?}", Type::Void)];
    unit.signatures = vec![fmt::Signature {
        func: fills,
        params: Vec::new(),
        ret: 0,
        result_repr: 0,
        ssa_params: Vec::new(),
        ssa_ret: 0,
    }];
    unit.scan_facts = vec![
        spells_a_string_at(spells),
        fmt::ScanFact {
            name: CELLS_ESCAPE.into(),
            data: if cells_escape {
                0u32.to_le_bytes().to_vec()
            } else {
                Vec::new()
            },
        },
    ];
    unit
}

fn lit(text: &str) -> fmt::LitString {
    fmt::LitString {
        bytes: text.into(),
        is_latin1: true,
        length: text.len() as u32,
    }
}

/// Appends to `func` references to its unit's strings 0 and 1.
fn address_two_strings(func: &mut fmt::Function) {
    func.code.resize(20, 0);
    func.relocs.extend([
        r(12, fmt::RelocKind::Page21, fmt::RelocTarget::StaticStr(0)),
        r(16, fmt::RelocKind::Page21, fmt::RelocTarget::StaticStr(1)),
    ]);
}

/// A program that declares `__new_S` and the helper's name, and links
/// [`sample`], whose `__new_B` also calls its helper, then
/// [`dependent`]. `__new_B` and `__new_S` address two strings of their
/// units, one of them of the same bytes in both; `__new_B` and the
/// second unit's helper loop.
fn program(dependent_cells_escape: bool) -> Module {
    let mut module = Module {
        funcs: ["__new_S", HELPER]
            .map(|name| Function::new(name, Type::Void))
            .into(),
        unit_code: vec![FuncId(0), FuncId(1)],
        ..Module::default()
    };
    let mut first = linkable(sample(), &module, 1, 2, true);
    let calls_helper = r(8, fmt::RelocKind::CallSite, fmt::RelocTarget::Func(1));
    first.functions[2].relocs.push(calls_helper);
    first.strings = vec![lit("hi"), lit("first")];
    address_two_strings(&mut first.functions[2]);
    first.functions[2].loops = vec![fmt::Loop { start: 0, end: 12 }];
    let mut second = linkable(dependent(), &module, 0, 0, dependent_cells_escape);
    second.fn_names.push(fmt::FnName {
        func: 2,
        name: "helper".into(),
        arity: 0,
        source: Some(0),
    });
    second.strings = vec![lit("second"), lit("hi")];
    address_two_strings(&mut second.functions[0]);
    second.functions[2].loops = vec![fmt::Loop { start: 4, end: 8 }];
    module.linked_units = vec![first.write().into(), second.write().into()];
    module
}

/// The loops of each placed function that has any, by its slot.
type Looped = Vec<(usize, Vec<(u32, u32)>)>;

/// The program's functions with the units placed, what placing them
/// adds, and the loops.
fn placed(module: &Module) -> (Vec<LinkFn>, Placed, Looped) {
    let names = ["__new_S", HELPER];
    let mut funcs: Vec<_> = (names.iter().enumerate())
        .map(|(fid, c_name)| LinkFn {
            name: program_symbol(LinkName::Declared {
                fid: fid as u32,
                c_name,
            }),
            bytes: Vec::new(),
            relocs: Vec::new(),
            frame: torajs_codegen::frame::FrameLayout::leaf_no_spill(),
            exported: false,
        })
        .collect();
    let mut kinds: Vec<_> = names.map(|c_name| Slot::External { c_name }).into();
    let mut looped = Vec::new();
    let placed = place::<MachO>(
        module,
        torajs_target::Isa::Aarch64,
        &mut funcs,
        &mut kinds,
        &mut looped,
    )
    .unwrap();
    assert!(kinds.iter().all(|k| matches!(k, Slot::Unit)));
    assert_eq!(kinds.len(), funcs.len());
    (funcs, placed, looped)
}

/// The helper's name is the first unit's: its function fills the
/// program's declaration, and the second unit's own is appended.
#[test]
fn two_units_place_in_link_order() {
    let module = program(false);
    assert_eq!(declared(&module).len(), 2);
    let (funcs, placed, looped) = placed(&module);

    let names: Vec<_> = funcs.iter().map(|f| f.name.spelled()).collect();
    assert_eq!(names.len(), 4);
    assert!(names[0].ends_with("__new_S"), "{names:?}");
    assert!(names[1].ends_with(HELPER), "{names:?}");
    assert!(names[2].ends_with("__new_B"), "{names:?}");
    assert_eq!(names[1], names[3]);
    assert_eq!(funcs[1].bytes, vec![0; 16]);
    assert_eq!(funcs[3].bytes, vec![1; 8]);

    let calls = |slot| RelocKind::CallSite {
        target: CallTarget::Func(FuncId(slot)),
    };
    let string = |i| RelocKind::Page21 {
        target_sym: program_symbol(LinkName::StrLit(i)).into_symbol(),
    };
    let kinds_of = |slot: usize| {
        let relocs = funcs[slot].relocs.iter();
        relocs.map(|r| format!("{:?}", r.kind)).collect::<Vec<_>>()
    };
    let spelled = |k: Vec<RelocKind>| k.iter().map(|k| format!("{k:?}")).collect::<Vec<_>>();
    assert_eq!(
        kinds_of(0),
        spelled(vec![
            calls(2),
            RelocKind::PageOff12 {
                target_sym: program_symbol(LinkName::UnitData { unit: 1, row: 0 }).into_symbol(),
            },
            calls(3),
            string(2),
            string(0),
        ])
    );
    assert_eq!(
        kinds_of(2),
        spelled(vec![
            RelocKind::AbsPtr64 {
                target_sym: program_symbol(LinkName::BoxedEntry(1)).into_symbol(),
            },
            calls(1),
            string(0),
            string(1),
        ])
    );

    assert_eq!(looped, [(2, vec![(0, 12)]), (3, vec![(4, 8)])]);
    check_tables(&placed);

    // the sample's function 0, which its fact lists, is not placed
    assert!(unit_cells_private(&module));
    assert!(!unit_cells_private(&program(true)));
}

/// The tables of [`program`]'s placed units: each unit's own rows, and
/// one list of strings that both share.
fn check_tables(placed: &Placed) {
    let strings: Vec<_> = (placed.strings.iter())
        .map(|s| (s.sym.spelled(), s.bytes.as_slice()))
        .collect();
    assert_eq!(
        strings,
        [
            ("__torajs_str_lit_0", b"hi".as_slice()),
            ("__torajs_str_lit_1", b"first"),
            ("__torajs_str_lit_2", b"second"),
            ("__torajs_str_lit_3", b"helper"),
        ]
    );
    let data: Vec<_> = (placed.data_globals.iter())
        .map(|d| d.sym.spelled())
        .collect();
    assert_eq!(data, ["%%udata.0.0", "%%udata.1.0"]);
    let facts: Vec<_> = (placed.facts.iter())
        .map(|f| (f.slot, f.symbol.as_str()))
        .collect();
    assert_eq!(facts, [(2, "__new_B"), (0, "__new_S")]);
    assert_eq!(placed.fn_names.len(), 1);
    let name = &placed.fn_names[0];
    assert_eq!(name.func_id, FuncId(3));
    let source = name.src_ptr_sym.as_ref().map(|s| s.spelled());
    assert_eq!((source, name.src_len), (Some("__torajs_str_lit_2"), 6));
}
