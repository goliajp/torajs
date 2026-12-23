use std::collections::HashMap;

use torajs_core::ssa::{FuncId, Function, Module, Type};
use torajs_link::symbol::lt::{CallTarget, RelocKind};
use torajs_link::symbol::{ProgramName as LinkName, program_symbol};
use torajs_unit as fmt;
use torajs_unit::{FunctionRow, RelocRow, UnitView};

use super::by_name::ByName;
use super::convert::At;
use super::reach::{owners, reached};
use super::strings::Strings;
use super::{check, reloc};

fn unit() -> Vec<u8> {
    sample().write()
}

fn r(offset: u32, kind: fmt::RelocKind, target: fmt::RelocTarget) -> fmt::Reloc {
    fmt::Reloc {
        offset,
        kind,
        target,
    }
}

fn f(symbol: &str, relocs: Vec<fmt::Reloc>) -> fmt::Function {
    fmt::Function {
        symbol: symbol.into(),
        code: vec![0; 16],
        frame: fmt::Frame {
            alloca_bytes: 16,
            callee_saved_gpr_mask: 0,
            callee_saved_fpr_mask: 0,
            fpr_save_bytes: 8,
            uses_calls: true,
            zeroed: Some(21),
            in_slots: 0,
            pops: 0,
        },
        loops: Vec::new(),
        relocs,
    }
}

/// `__new_A` calls a private helper and addresses a string and a data
/// global; `__new_B` takes the helper's boxed entry; the init is empty.
fn sample() -> fmt::Unit {
    use fmt::RelocKind::*;
    use fmt::RelocTarget::*;
    fmt::Unit {
        name: "error".into(),
        isa: fmt::Isa::Aarch64,
        format: fmt::Format::MachO,
        target_facts: Vec::new(),
        source_hash: [0; 32],
        tags: 1..1,
        deps: Vec::new(),
        init: 3,
        exports: Vec::new(),
        types: Vec::new(),
        signatures: Vec::new(),
        classes: Vec::new(),
        methods: Vec::new(),
        anon_layouts: Vec::new(),
        data: vec![fmt::DataGlobal {
            name: "__tm.error.76d2739757769147.__fncell_naked_x".into(),
            size: 8,
            align: 8,
            init: Vec::new(),
            ty: None,
        }],
        data_relocs: Vec::new(),
        strings: vec![fmt::LitString {
            bytes: b"hi".to_vec(),
            is_latin1: true,
            length: 2,
        }],
        fn_names: Vec::new(),
        functions: vec![
            f(
                "__new_A",
                vec![
                    r(0, CallSite, Func(1)),
                    r(4, Page21, StaticStr(0)),
                    r(8, PageOff12, Data(0)),
                ],
            ),
            f(
                "__tm.error.76d2739757769147.helper",
                vec![r(0, CallSite, Runtime("__torajs_x".into()))],
            ),
            f("__new_B", vec![r(0, AbsPtr64, BoxedEntry(1))]),
            f("__tmr.error.76d2739757769147.init", Vec::new()),
        ],
        scan_facts: Vec::new(),
    }
}

#[test]
fn a_declared_function_places_what_its_code_reaches() {
    let bytes = unit();
    let view = UnitView::parse(&bytes).expect("the sample parses");
    let views = [view];
    let reached = |names: &[&'static str]| {
        let declared: HashMap<&str, usize> = names.iter().map(|n| (*n, 0)).collect();
        reached(&views, &declared, &owners(&views)).remove(0)
    };
    assert_eq!(reached(&["__new_A"]), [true, true, false, false]);
    assert_eq!(reached(&["__new_B"]), [false, true, true, false]);
    assert_eq!(reached(&[]), [false; 4]);
}

#[test]
fn relocations_read_in_the_program_s_terms() {
    let bytes = unit();
    let view = UnitView::parse(&bytes).expect("the sample parses");
    let mut module = Module::default();
    module
        .strings
        .push(torajs_core::ssa::StringLiteral::encode_from_str("other"));
    let mut strings = Strings::of(&module);
    let slots = [Some(7), Some(20), Some(21), None];
    let at = At {
        view: &view,
        unit: 0,
        slots: &slots,
        by_name: &ByName::new(),
    };
    let mut all = |u: usize| {
        let row = view.row::<FunctionRow>(u);
        (view.rows_in::<RelocRow>(row.relocs))
            .map(|r| {
                format!(
                    "{:?}",
                    reloc::<torajs_link::format::MachO>(&at, &mut strings, r)
                        .unwrap()
                        .kind
                )
            })
            .collect::<Vec<_>>()
    };
    let spelled =
        |kinds: Vec<RelocKind>| kinds.iter().map(|k| format!("{k:?}")).collect::<Vec<_>>();
    assert_eq!(
        all(0),
        spelled(vec![
            RelocKind::CallSite {
                target: CallTarget::Func(FuncId(20))
            },
            RelocKind::Page21 {
                target_sym: program_symbol(LinkName::StrLit(1)).into_symbol()
            },
            RelocKind::PageOff12 {
                target_sym: program_symbol(LinkName::UnitData { unit: 0, row: 0 }).into_symbol()
            },
        ])
    );
    assert_eq!(
        all(1),
        spelled(vec![RelocKind::CallSite {
            target: CallTarget::Extern(
                torajs_link::symbol::c_symbol::<torajs_link::format::MachO>("__torajs_x")
            )
        }])
    );
    assert_eq!(
        all(2),
        spelled(vec![RelocKind::AbsPtr64 {
            target_sym: program_symbol(LinkName::BoxedEntry(20)).into_symbol()
        }])
    );
    // the string the unit added is the program's next, once
    assert_eq!(strings.added.len(), 1);
    assert_eq!(strings.added[0].sym.spelled(), "__torajs_str_lit_1");
}

/// A filled declaration's parameters are checked against the unit's
/// signature though nothing in the program calls it.
#[test]
fn a_declaration_s_parameters_are_the_unit_s() {
    let with = |param: Type| {
        let mut u = sample();
        u.types = vec![format!("{:?}", Type::I64), format!("{:?}", Type::Void)];
        u.signatures = vec![fmt::Signature {
            func: 0,
            params: Vec::new(),
            ret: 1,
            result_repr: 0,
            ssa_params: vec![0],
            ssa_ret: 1,
        }];
        let bytes = u.write();
        let mut module = Module::default();
        let mut f = Function::new("__new_A", Type::Void);
        f.add_param(param, "x");
        module.funcs.push(f);
        let view = UnitView::parse(&bytes).expect("the sample parses");
        check::signatures(&view, &module, &[Some(0), None, None, None])
    };
    assert_eq!(with(Type::I64), Ok(()));
    let err = with(Type::F64).expect_err("an f64 parameter is not the unit's i64");
    assert!(err.contains("takes"), "{err}");
}

#[test]
fn a_unit_reference_by_name_lands_on_a_slot_in_every_format() {
    use torajs_link::format::{Elf64, MachO, Pe};
    use torajs_target::Isa::{Aarch64, X86_64};

    check_external_targets::<MachO>(fmt::Format::MachO, Aarch64, "_");
    check_external_targets::<Elf64>(fmt::Format::Elf64, X86_64, "");
    check_external_targets::<Pe>(fmt::Format::Pe, X86_64, "");
}

fn check_external_targets<F: torajs_link::format::ObjectFormat>(
    format: fmt::Format,
    isa: torajs_target::Isa,
    c_prefix: &str,
) {
    use fmt::ProgramName;
    use fmt::RelocTarget::Program;
    use torajs_codegen::frame::FrameLayout;
    use torajs_link::link_config::LinkFn;

    let f = Function::new("__new_A", Type::Void);
    let mut module = Module {
        funcs: vec![f],
        unit_code: vec![FuncId(0)],
        ..Module::default()
    };
    let mut unit = sample();
    unit.format = format;
    unit.isa = match isa {
        torajs_target::Isa::Aarch64 => fmt::Isa::Aarch64,
        torajs_target::Isa::X86_64 => fmt::Isa::X86_64,
        torajs_target::Isa::Wasm32 => unreachable!("the test uses native formats"),
    };
    unit.target_facts = format!("{:?}", module.target).into_bytes();
    unit.types.push(format!("{:?}", Type::Void));
    unit.signatures.push(fmt::Signature {
        func: 0,
        params: Vec::new(),
        ret: 0,
        result_repr: 0,
        ssa_params: Vec::new(),
        ssa_ret: 0,
    });
    unit.scan_facts.push(fmt::ScanFact {
        name: crate::link_facts::FACT.into(),
        data: crate::link_facts::encode(&module, &[FuncId(0)]).unwrap(),
    });
    let helper = &mut unit.functions[1];
    helper.code.resize(20, 0);
    for (i, name) in [
        ProgramName::Vtable("Example".into()),
        ProgramName::VdDecl("__new_A".into()),
        ProgramName::LinkedUnit("__new_A".into()),
        ProgramName::Named("__new_A".into()),
    ]
    .into_iter()
    .enumerate()
    {
        helper.relocs.push(fmt::Reloc {
            offset: 4 * (i as u32 + 1),
            kind: match isa {
                torajs_target::Isa::Aarch64 => fmt::RelocKind::Page21,
                torajs_target::Isa::X86_64 => fmt::RelocKind::Pc32,
                torajs_target::Isa::Wasm32 => unreachable!("the test uses native formats"),
            },
            target: Program(name),
        });
    }
    let bytes = unit.write();
    assert_eq!(UnitView::parse(&bytes).unwrap().to_unit(), unit);
    module.linked_units = vec![bytes.into()];
    let mut funcs = vec![LinkFn {
        name: program_symbol(LinkName::Declared {
            fid: 0,
            c_name: "__new_A",
        }),
        bytes: Vec::new(),
        relocs: Vec::new(),
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }];
    let mut slots = vec![super::Slot::External { c_name: "__new_A" }];
    super::place::<F>(&module, isa, &mut funcs, &mut slots, &mut Vec::new()).unwrap();
    assert_eq!(funcs.len(), 2);
    assert!(matches!(
        slots.as_slice(),
        [super::Slot::Unit, super::Slot::Unit]
    ));
    let placed = funcs[1]
        .relocs
        .iter()
        .map(|r| match &r.kind {
            RelocKind::CallSite {
                target: CallTarget::Extern(name),
            }
            | RelocKind::Page21 { target_sym: name }
            | RelocKind::Pc32 { target_sym: name } => name.spelled(),
            other => panic!("unexpected relocation {other:?}"),
        })
        .collect::<Vec<_>>();
    let declaration = program_symbol(LinkName::FnAddr(0)).into_symbol();
    let declaration = declaration.spelled();
    assert_eq!(
        placed,
        [
            format!("{c_prefix}__torajs_x").as_str(),
            "__vtable_Example",
            declaration,
            declaration,
            declaration,
        ]
    );
}

mod faces;
mod two_units;
