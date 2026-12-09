use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::*;

fn s(x: &str) -> String {
    x.into()
}

fn frame(alloca_bytes: u32, zeroed: Option<u32>) -> Frame {
    Frame {
        alloca_bytes,
        callee_saved_gpr_mask: 0x0018_0000,
        callee_saved_fpr_mask: 0x0300,
        fpr_save_bytes: 8,
        uses_calls: zeroed.is_some(),
        zeroed,
        in_slots: 2,
        pops: 1,
    }
}

fn reloc(offset: u32, kind: RelocKind, target: RelocTarget) -> Reloc {
    Reloc {
        offset,
        kind,
        target,
    }
}

/// The sample's functions.
fn functions() -> Vec<Function> {
    let f = |sym: &str, code: Vec<u8>, frame, loops, relocs| Function {
        symbol: s(sym),
        code,
        frame,
        loops,
        relocs,
    };
    vec![
        f(
            "__tm.events.d9d0ff16ca5c9215.EventEmitter_on",
            (0..32).collect(),
            frame(32, Some(21)),
            vec![Loop { start: 4, end: 24 }, Loop { start: 8, end: 16 }],
            vec![
                reloc(0, RelocKind::CallSite, RelocTarget::Func(1)),
                reloc(4, RelocKind::Page21, RelocTarget::StaticStr(1)),
                reloc(8, RelocKind::PageOff12, RelocTarget::StaticStr(1)),
                reloc(
                    12,
                    RelocKind::CallSite,
                    RelocTarget::Runtime(s("__torajs_rc_dec")),
                ),
                reloc(16, RelocKind::Page21, RelocTarget::Data(0)),
                reloc(24, RelocKind::AbsPtr64, RelocTarget::BoxedEntry(0)),
            ],
        ),
        f(
            "__tm.events.d9d0ff16ca5c9215.emit",
            vec![0xd6; 12],
            frame(0, None),
            vec![],
            vec![
                reloc(0, RelocKind::Pc32, RelocTarget::DynStr(0)),
                reloc(
                    8,
                    RelocKind::Page21,
                    RelocTarget::Program(ProgramName::Vtable(s("Foo"))),
                ),
            ],
        ),
        f(
            "__tmr.events.d9d0ff16ca5c9215.init",
            vec![1, 2, 3, 4],
            frame(16, None),
            vec![],
            vec![],
        ),
    ]
}

fn method(
    class: u32,
    name: &str,
    func: u32,
    kind: MethodKind,
    is_static: bool,
    twin: Option<u32>,
) -> Method {
    Method {
        class,
        name: s(name),
        func,
        kind,
        is_static,
        adapter: 1,
        twin,
        flags: MethodFlags {
            this_free: is_static,
            twin_primary: false,
            declared_here: true,
            touches_private: twin.is_some(),
        },
    }
}

/// A unit with at least two rows in every section that holds rows.
pub(crate) fn sample() -> Unit {
    let functions = functions();
    let field = |name: &str, offset, ty, type_tag| Field {
        name: s(name),
        offset,
        ty,
        type_tag,
    };
    Unit {
        name: s("events"),
        isa: Isa::Aarch64,
        format: Format::MachO,
        target_facts: vec![9, 8, 7, 6, 5],
        source_hash: core::array::from_fn(|i| i as u8 * 7),
        tags: 200..216,
        deps: vec![s("stream"), s("internal/buffer")],
        init: 2,
        exports: vec![
            Export {
                name: s("EventEmitter"),
                target: ExportTarget::Class(0),
            },
            Export {
                name: s("once"),
                target: ExportTarget::Function(1),
            },
            Export {
                name: s("errorMonitor"),
                target: ExportTarget::Data(1),
            },
            Export {
                name: s("Listener"),
                target: ExportTarget::Type(2),
            },
        ],
        types: vec![s("number"), s("string"), s("(...args: any[]) => void")],
        signatures: vec![
            Signature {
                func: 0,
                params: vec![1, 2],
                ret: 0,
                result_repr: 3,
                ssa_params: vec![0, 1],
                ssa_ret: 0,
            },
            Signature {
                func: 1,
                params: vec![],
                ret: 1,
                result_repr: 0,
                ssa_params: vec![2],
                ssa_ret: 1,
            },
        ],
        classes: vec![
            Class {
                name: s("EventEmitter"),
                parent: None,
                tag: 200,
                ctor: Some(0),
                drop: Some(1),
                fields: vec![
                    field("_events", 8, Some(2), 9),
                    field("_maxListeners", 16, None, 2),
                ],
                is_named: true,
                is_generic: false,
                shown: None,
            },
            Class {
                name: s("Sub"),
                parent: Some(0),
                tag: 215,
                ctor: None,
                drop: None,
                fields: vec![field("extra", 24, Some(1), 4)],
                is_named: true,
                is_generic: true,
                shown: Some((0, 3)),
            },
        ],
        methods: vec![
            method(0, "on", 0, MethodKind::Method, false, Some(2)),
            method(0, "maxListeners", 1, MethodKind::Getter, false, None),
            method(1, "defaultMaxListeners", 1, MethodKind::Setter, true, None),
        ],
        anon_layouts: vec![
            AnonLayout {
                shape: s("{listener,once}"),
                tag: 201,
            },
            AnonLayout {
                shape: s("{}"),
                tag: 202,
            },
        ],
        data: vec![
            DataGlobal {
                name: s("__tm.events.d9d0ff16ca5c9215.default_max"),
                size: 8,
                align: 8,
                init: vec![10],
                ty: Some(0),
            },
            DataGlobal {
                name: s("__tm.events.d9d0ff16ca5c9215.errorMonitor"),
                size: 24,
                align: 8,
                init: vec![0; 16],
                ty: None,
            },
        ],
        data_relocs: vec![
            DataReloc {
                data: 1,
                offset: 0,
                kind: RelocKind::AbsPtr64,
                target: RelocTarget::StaticStr(0),
            },
            DataReloc {
                data: 1,
                offset: 8,
                kind: RelocKind::AbsPtr64,
                target: RelocTarget::Program(ProgramName::Vtable(s("EventEmitter"))),
            },
        ],
        strings: vec![
            LitString {
                bytes: b"newListener".to_vec(),
                is_latin1: true,
                length: 11,
            },
            LitString {
                bytes: vec![0x3d, 0xd8, 0x00, 0xde],
                is_latin1: false,
                length: 2,
            },
        ],
        fn_names: vec![
            FnName {
                func: 0,
                name: s("on"),
                arity: 2,
                source: Some(1),
            },
            FnName {
                func: 1,
                name: s("emit"),
                arity: 1,
                source: None,
            },
        ],
        functions,
        scan_facts: vec![
            ScanFact {
                name: s("live_field_census"),
                data: vec![1, 0, 0, 0],
            },
            ScanFact {
                name: s("arr_head_census"),
                data: vec![],
            },
        ],
    }
}

#[test]
fn round_trip_is_field_for_field() {
    let unit = sample();
    let bytes = unit.write();
    let view = UnitView::parse(&bytes).unwrap();
    assert_eq!(view.to_unit(), unit);
}

#[test]
fn write_of_parsed_write_is_byte_identical() {
    let bytes = sample().write();
    let again = UnitView::parse(&bytes).unwrap().to_unit().write();
    assert_eq!(again, bytes);
}

#[test]
fn every_row_section_holds_two_rows() {
    let bytes = sample().write();
    let view = UnitView::parse(&bytes).unwrap();
    for section in Section::ALL {
        let n = view.count(section);
        if section == Section::Judgments {
            assert_eq!(n, 0);
        } else {
            assert!(n >= 2, "{section:?} has {n} rows");
        }
    }
}

#[test]
fn view_reads_rows_in_place() {
    let bytes = sample().write();
    let view = UnitView::parse(&bytes).unwrap();
    assert_eq!(view.name(), "events");
    assert_eq!(view.tags(), 200..216);
    let d: DataRow = view.row(0);
    assert_eq!(d.ty, Some(0));
    let dr: DataRelocRow = view.row(1);
    assert_eq!(
        dr.target,
        RelocTargetRef::Program(ProgramName::Vtable("EventEmitter"))
    );
    let c: ClassRow = view.row(0);
    assert_eq!(c.drop, Some(1));
    assert_eq!(view.source_hash()[3], 21);
    let f: FunctionRow = view.row(0);
    assert_eq!(f.frame.zeroed, Some(21));
    assert_eq!(f.loops.len(), 2);
    let r: Vec<RelocRow> = view.rows_in(f.relocs).collect();
    assert_eq!(r[3].target, RelocTargetRef::Runtime("__torajs_rc_dec"));
    let c: ClassRow = view.row(1);
    let fields: Vec<&str> = view.rows_in(c.fields).map(|f| f.name).collect();
    assert_eq!(fields, ["extra"]);
    let sig: SignatureRow = view.row(0);
    let params: Vec<u32> = view.rows_in(sig.params).map(|p| p.ty).collect();
    assert_eq!(params, [1, 2]);
    let ssa: Vec<u32> = view.rows_in(sig.ssa_params).map(|p| p.ty).collect();
    assert_eq!(ssa, [0, 1]);
    let c: ClassRow = view.row(1);
    assert_eq!((c.is_generic, c.shown), (true, Some((0, 3))));
    let m: MethodRow = view.row(0);
    assert_eq!((m.adapter, m.twin), (1, Some(2)));
    assert!(m.flags.declared_here && m.flags.touches_private);
}

#[test]
fn empty_lists_round_trip() {
    let mut unit = sample();
    unit.deps.clear();
    unit.classes.truncate(1);
    unit.classes[0].fields.clear();
    unit.methods.retain(|m| m.class == 0);
    unit.scan_facts.clear();
    unit.data_relocs.clear();
    let bytes = unit.write();
    assert_eq!(UnitView::parse(&bytes).unwrap().to_unit(), unit);
}
