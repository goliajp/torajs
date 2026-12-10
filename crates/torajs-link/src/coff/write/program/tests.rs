//! The program object read back with the COFF reader.

use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
use torajs_codegen::frame::FrameLayout;
use torajs_core::ssa::FuncId;
use torajs_pe::{
    IMAGE_REL_AMD64_ADDR32NB, IMAGE_REL_AMD64_ADDR64, IMAGE_REL_AMD64_REL32,
    IMAGE_SYM_CLASS_EXTERNAL, IMAGE_SYM_CLASS_STATIC,
};
use torajs_rtimage::archive::ArMember;
use torajs_rtimage::member_name::MemberName;

use super::write_program_object;
use crate::coff::read::object::CoffMemberObj;
use crate::format::{Elf64, ElfMachine, MachO};
use crate::link_config::{
    LinkConfig, UserClassNameEntry, UserDataGlobalEntry, UserFnNameEntry, UserStringEntry,
    UserStringKind, UserVtableEntry,
};
use crate::member_record::{
    MemberObject, RelocKind as Kind, RelocTarget, SymbolPlace, SymbolScope,
};
use crate::resolve::SymTable;
use crate::user_strings_layout::STR_HEADER_SIZE;

pub(crate) fn func(name: &str, bytes: &[u8], relocs: Vec<Reloc>) -> CompiledFunction {
    CompiledFunction {
        name: crate::symbol::test_function(name),
        bytes: bytes.to_vec(),
        relocs,
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

pub(crate) fn reloc(byte_offset: u32, kind: RelocKind) -> Reloc {
    Reloc { byte_offset, kind }
}

pub(crate) fn call(byte_offset: u32, target: CallTarget) -> Reloc {
    reloc(byte_offset, RelocKind::CallSite { target })
}

pub(crate) fn pc32(byte_offset: u32, sym: &str) -> Reloc {
    reloc(
        byte_offset,
        RelocKind::Pc32 {
            target_sym: crate::symbol::test_symbol(sym),
        },
    )
}

/// The config of `funcs`, entered at `main`, under a format of no
/// symbol prefix, which the PE one is too.
pub(crate) fn config(funcs: Vec<CompiledFunction>) -> LinkConfig<Elf64> {
    let x64 = Elf64 {
        machine: ElfMachine::X86_64,
    };
    config_in(x64, funcs)
}

pub(crate) fn config_in<F>(format: F, funcs: Vec<CompiledFunction>) -> LinkConfig<F> {
    LinkConfig {
        format,
        user_loops: Default::default(),
        funcs,
        entry: crate::symbol::test_symbol("main"),
        sym_table: SymTable::new(),
        codesign_ident: "tora".into(),
        dead_strip: false,
        strip_member_symbols: false,
        elidable_sites: Vec::new(),
        guarded_stubs: Vec::new(),
        image: torajs_rtimage::image::build(&[]).unwrap().into(),
        strings: Vec::new(),
        data_globals: Vec::new(),
        vtable_globals: Vec::new(),
        class_layouts: Vec::new(),
        force_emit_class_layouts_globals: false,
        fn_name_globals: Vec::new(),
        force_emit_fn_name_globals: false,
        class_names: Vec::new(),
        force_emit_class_names_globals: false,
        baked_regex_entries: Vec::new(),
    }
}

pub(crate) fn global(sym: &str) -> UserDataGlobalEntry {
    UserDataGlobalEntry {
        sym: crate::symbol::test_function(sym),
        size: 8,
        align_log2: 3,
    }
}

/// The string `bytes` as literal `n`, its payload under
/// `__torajs_str_dyn_<n>`.
fn string(n: u32, bytes: &[u8]) -> UserStringEntry {
    UserStringEntry {
        sym: crate::symbol::test_function(&format!("__torajs_str_lit_{n}")),
        bytes: bytes.to_vec(),
        is_latin1: true,
        length: bytes.len() as u32,
        kind: UserStringKind::StaticStr,
        payload_alias: Some(crate::symbol::test_function(&format!(
            "__torajs_str_dyn_{n}"
        ))),
    }
}

fn parse(bytes: &[u8]) -> CoffMemberObj<'_> {
    CoffMemberObj::parse(ArMember {
        name: MemberName::new("program.obj"),
        data: bytes,
    })
    .unwrap()
}

/// The ordinal of the section `name`.
fn ordinal(o: &CoffMemberObj<'_>, name: &[u8]) -> u32 {
    (o.sections().iter())
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no {}", String::from_utf8_lossy(name)))
        .ordinal
}

/// The name of row `row`.
fn row_name<'a>(o: &CoffMemberObj<'a>, row: u32) -> &'a [u8] {
    let syms = o.symbols().unwrap();
    syms.iter().find(|s| s.index == row).unwrap().name
}

fn i64_at(b: &[u8], at: usize) -> i64 {
    i64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

fn i32_at(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// `call f1; ret` and `ret`, 16 bytes apart.
fn two_functions() -> Vec<CompiledFunction> {
    vec![
        func(
            "main",
            &[0xe8, 0xfc, 0xff, 0xff, 0xff, 0xc3],
            vec![call(1, CallTarget::Func(FuncId(1)))],
        ),
        func("f1", &[0xc3], Vec::new()),
    ]
}

#[test]
fn a_relative_slot_holds_the_difference_of_offsets_and_needs_no_relocation() {
    let mut cfg = config(two_functions());
    let slot = |i| Some(torajs_codegen::FuncId(i));
    cfg.vtable_globals = vec![UserVtableEntry {
        sym: crate::symbol::test_function("__vtable_A"),
        slot_fids: vec![slot(1), None, slot(0)],
    }];
    let bytes = write_program_object(&cfg);
    let o = parse(&bytes);
    let text = ordinal(&o, b".text");
    assert!(o.relocs(text).unwrap().is_empty());
    let code = o.payload(text).unwrap();
    // f1 at 16, the table past it on 8
    assert_eq!(code[16], 0xc3);
    assert_eq!(i32_at(code, 1), 16 - 5);
    let table = 24;
    assert_eq!(code.len(), table + 24);
    assert_eq!(i64_at(code, table), 16 - 24);
    assert_eq!(i64_at(code, table + 8), 0);
    assert_eq!(i64_at(code, table + 16), -24);
}

#[test]
fn a_rel32_out_of_text_holds_the_elf_addend_plus_four_and_the_offset() {
    // call far; lea rax, [str]; mov [g2], 0 (an imm8 after the field)
    let code = [
        0xe8, 0xfc, 0xff, 0xff, 0xff, 0x48, 0x8d, 0x05, 0xfc, 0xff, 0xff, 0xff, 0x48, 0xc7, 0x05,
        0xf8, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0xc3,
    ];
    let relocs = vec![
        call(1, CallTarget::Extern(crate::symbol::test_symbol("far"))),
        pc32(8, "__torajs_str_dyn_0"),
        pc32(15, "g2"),
    ];
    let mut cfg = config(vec![func("main", &code, relocs)]);
    cfg.strings = vec![string(0, b"hi")];
    cfg.data_globals = vec![global("g1"), global("g2")];
    let bytes = write_program_object(&cfg);
    let o = parse(&bytes);
    let text = ordinal(&o, b".text");
    let fields = o.payload(text).unwrap();
    // each field is the ELF addend, 4 more for COFF, plus the target's offset
    const COFF: i32 = 4;
    assert_eq!(i32_at(fields, 1), -4 + COFF);
    assert_eq!(i32_at(fields, 8), -4 + COFF + STR_HEADER_SIZE as i32);
    assert_eq!(i32_at(fields, 15), -8 + COFF + 8);
    let relocs = o.relocs(text).unwrap();
    let to: Vec<(u32, &[u8], u16)> = (relocs.iter())
        .map(|r| {
            let name = row_name(&o, r.symbol_table_index);
            (r.virtual_address, name, r.kind)
        })
        .collect();
    let rel32 = IMAGE_REL_AMD64_REL32;
    assert_eq!(
        to,
        [
            (1, b"far".as_slice(), rel32),
            (8, b".rdata", rel32),
            (15, b".bss", rel32)
        ]
    );
    // the reader's addend is the ELF one plus the target's offset
    let read = o.reloc_records(text).unwrap();
    let addends: Vec<i64> = read.iter().map(|r| r.addend).collect();
    assert_eq!(addends, [-4, -4 + i64::from(STR_HEADER_SIZE), -8 + 8]);
    assert!(read.iter().all(|r| r.kind == Kind::Rel32));
}

#[test]
fn each_pointer_slot_has_one_addr64_holding_its_target_offset() {
    let mut cfg = config(two_functions());
    cfg.strings = vec![string(0, b"main"), string(1, b"Point")];
    cfg.fn_name_globals = vec![UserFnNameEntry {
        func_id: torajs_codegen::FuncId(1),
        name_ptr_sym: crate::symbol::test_symbol("__torajs_str_dyn_0"),
        name_len: 4,
        arity: 0,
        src_ptr_sym: None,
        src_len: 0,
    }];
    cfg.class_names = vec![UserClassNameEntry {
        class_tag: 1,
        name_ptr_sym: crate::symbol::test_symbol("__torajs_str_dyn_1"),
        name_len: 5,
        shown: (0, 0),
    }];
    let bytes = write_program_object(&cfg);
    let o = parse(&bytes);
    let rdata = ordinal(&o, b".rdata");
    let tables = o.payload(rdata).unwrap();
    let mut slots: Vec<(&[u8], i64)> = (o.relocs(rdata).unwrap().iter())
        .map(|r| {
            assert_eq!(r.kind, IMAGE_REL_AMD64_ADDR64);
            let at = r.virtual_address as usize;
            (row_name(&o, r.symbol_table_index), i64_at(tables, at))
        })
        .collect();
    slots.sort();
    // each literal is a header and its payload padded to 8
    let hdr = i64::from(STR_HEADER_SIZE);
    let second = i64::from((STR_HEADER_SIZE + 4).next_multiple_of(8));
    assert_eq!(
        slots,
        [
            (b".rdata".as_slice(), hdr),
            (b".rdata", second + hdr),
            (b".text", 16)
        ]
    );
}

#[test]
fn only_the_entry_exports_and_runtime_tables_are_external() {
    let mut funcs = two_functions();
    funcs.push(func("__torajs_obj_alloc", &[0xc3], Vec::new()));
    funcs[2].exported = true;
    funcs.push(func("__torajs_math_maxarr", &[0xc3], Vec::new()));
    let mut cfg = config(funcs);
    cfg.data_globals = vec![global("pow")];
    cfg.force_emit_class_layouts_globals = true;
    cfg.force_emit_fn_name_globals = true;
    cfg.vtable_globals = vec![
        UserVtableEntry {
            sym: crate::symbol::test_function("__vtable_A"),
            slot_fids: vec![Some(torajs_codegen::FuncId(1))],
        },
        UserVtableEntry {
            sym: crate::symbol::stand_in::<crate::format::Pe>(
                crate::symbol::StandIn::__torajs_then_twins,
            ),
            slot_fids: vec![Some(torajs_codegen::FuncId(1))],
        },
    ];
    let bytes = write_program_object(&cfg);
    let o = parse(&bytes);
    let mut external: Vec<&[u8]> = Vec::new();
    for s in o.symbol_table().unwrap() {
        if matches!(s.place, SymbolPlace::Section { .. }) && s.scope == SymbolScope::Global {
            external.push(s.name);
        }
    }
    external.sort();
    assert_eq!(
        external,
        [
            b"__torajs_class_layouts".as_slice(),
            b"__torajs_fn_name_table",
            b"__torajs_fn_name_table_count",
            b"__torajs_n_class_layouts",
            b"__torajs_obj_alloc",
            b"__torajs_then_twins",
            b"main",
        ]
    );
    // the rest have no symbol of their own: only the sections do
    let statics: Vec<&[u8]> = (o.symbols().unwrap().iter())
        .filter(|s| s.sym.storage_class == IMAGE_SYM_CLASS_STATIC)
        .map(|s| s.name)
        .collect();
    assert_eq!(statics, [b".text".as_slice(), b".rdata", b".bss"]);
    let classes: Vec<u8> = (o.symbols().unwrap().iter())
        .map(|s| s.sym.storage_class)
        .collect();
    assert!(
        classes
            .iter()
            .all(|&c| c == IMAGE_SYM_CLASS_STATIC || c == IMAGE_SYM_CLASS_EXTERNAL)
    );
}

#[test]
fn the_table_names_follow_the_format_spelling() {
    // Mach-O's prefix: the twin table the runtime reads is spelled
    // with it, a table of the same C name without it is not the one
    let mut cfg = config_in(MachO::ARM64, two_functions());
    cfg.vtable_globals = vec![
        UserVtableEntry {
            sym: crate::symbol::stand_in::<MachO>(crate::symbol::StandIn::__torajs_then_twins),
            slot_fids: vec![None],
        },
        UserVtableEntry {
            sym: crate::symbol::test_function("__torajs_then_twins"),
            slot_fids: vec![None],
        },
    ];
    let bytes = write_program_object(&cfg);
    let o = parse(&bytes);
    let external: Vec<&[u8]> = (o.symbol_table().unwrap().iter())
        .filter(|s| s.scope == SymbolScope::Global)
        .map(|s| s.name)
        .collect();
    assert_eq!(external, [b"main".as_slice(), b"___torajs_then_twins"]);
}

#[test]
fn each_function_with_a_frame_has_its_pdata_entries_over_its_range() {
    let mut funcs = two_functions();
    funcs[0].frame = FrameLayout::from_alloca_bytes(16, true);
    funcs.push(func("f2", &[0x90; 40], Vec::new()));
    funcs[2].frame = FrameLayout::from_alloca_bytes(0, true);
    let bytes = write_program_object(&config(funcs));
    let o = parse(&bytes);
    let pdata = ordinal(&o, b".pdata");
    let entries: Vec<[u32; 3]> = (o.payload(pdata).unwrap().chunks(12))
        .map(|e| [0, 4, 8].map(|k| u32::from_le_bytes(e[k..k + 4].try_into().unwrap())))
        .collect();
    // main at 0, 6 bytes; f1 a leaf; f2 at 32, 40 bytes
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0][..2], [0, 6]);
    assert_eq!(entries[1][..2], [32, 72]);
    let to: Vec<(u32, &[u8], u16)> = (o.relocs(pdata).unwrap().iter())
        .map(|r| {
            (
                r.virtual_address,
                row_name(&o, r.symbol_table_index),
                r.kind,
            )
        })
        .collect();
    let nb = IMAGE_REL_AMD64_ADDR32NB;
    assert_eq!(to.len(), 3 * entries.len());
    for (k, row) in (0..).zip(to.chunks(3)) {
        assert_eq!(row[0], (12 * k, b".text".as_slice(), nb));
        assert_eq!(row[1], (12 * k + 4, b".text".as_slice(), nb));
        assert_eq!(row[2], (12 * k + 8, b".xdata".as_slice(), nb));
    }
    for s in o.sections() {
        let records = o.reloc_records(s.ordinal).unwrap();
        assert!(
            records
                .iter()
                .all(|r| matches!(r.target, RelocTarget::Symbol(_)))
        );
    }
}
