//! A program linked for a process that holds the prelinked runtime
//! image: runtime calls land on the image's exports at their placed
//! addresses, the program's tables are reported, and a program
//! function that would shadow an export is refused.

use std::sync::OnceLock;

use torajs_codegen::frame::FrameLayout;
use torajs_link::exec_user_entries::{UserDataGlobalEntry, UserVtableEntry};
use torajs_link::format::MachO;
use torajs_link::link_config::LinkConfig;
use torajs_link::rtlinked_build::{USER_TABLE_NAMES, build_rtlinked_image};
use torajs_link::rtlinked_format::RtLinkedImage;
use torajs_link::rtlinked_program::{ProgramLinkError, link_program_for_image};
use torajs_link::symbol::lt::CompiledFunction;
use torajs_link::symbol::lt::{CallTarget, Reloc, RelocKind};
use torajs_macho::load_command::LC_MAIN;

use torajs_link::symbol::{
    ProgramName, SsaName, StandIn, c_symbol, entry, program_symbol, stand_in,
};

const BASE: u64 = 0x100_0000_0000;
const PROGRAM_AT: u64 = BASE - (64 << 20);
const RC_INC: &str = "___torajs_rc_inc";
const THEN_TWINS: &str = "___torajs_then_twins";
const TAIL_ARGV: &str = "___torajs_tail_argv";

fn image() -> RtLinkedImage<'static> {
    static BLOB: OnceLock<Vec<u8>> = OnceLock::new();
    let blob = BLOB.get_or_init(|| {
        build_rtlinked_image(torajs_rtimage_test::TORAJS_RUNTIME_IMAGE, BASE)
            .expect("build the embedded runtime")
    });
    RtLinkedImage::parse(blob).expect("parse")
}

/// `name`: `bl ___torajs_rc_inc; ret`.
fn calls_rc_inc(name: &str) -> CompiledFunction {
    let mut bytes = 0x9400_0000u32.to_le_bytes().to_vec();
    bytes.extend_from_slice(&0xD65F_03C0u32.to_le_bytes());
    CompiledFunction {
        name: program_symbol(ProgramName::Fn {
            name: SsaName::function(&torajs_core::ssa::Function::new(
                name,
                torajs_core::ssa::Type::I64,
            )),
            local: false,
        }),
        bytes,
        relocs: vec![Reloc {
            byte_offset: 0,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(c_symbol::<MachO>("__torajs_rc_inc")),
            },
        }],
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

fn cfg(funcs: Vec<CompiledFunction>) -> LinkConfig<MachO> {
    LinkConfig {
        format: MachO::ARM64,
        user_loops: Default::default(),
        funcs,
        entry: entry::<MachO>().symbol().clone(),
        sym_table: Default::default(),
        codesign_ident: "tora".into(),
        dead_strip: false,
        strip_member_symbols: true,
        elidable_sites: Vec::new(),
        guarded_stubs: Vec::new(),
        image: Vec::new().into(),
        strings: Vec::new(),
        data_globals: Vec::new(),
        vtable_globals: Vec::new(),
        class_layouts: Vec::new(),
        force_emit_class_layouts_globals: true,
        fn_name_globals: Vec::new(),
        force_emit_fn_name_globals: true,
        class_names: Vec::new(),
        force_emit_class_names_globals: true,
        baked_regex_entries: Vec::new(),
    }
}

fn u32_at(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}

/// File offset of the entry point (`LC_MAIN`'s `entryoff`).
fn entry_off(m: &[u8]) -> usize {
    let mut lc = 32;
    for _ in 0..u32_at(m, 16) {
        if u32_at(m, lc) == LC_MAIN {
            return u64::from_le_bytes(m[lc + 8..lc + 16].try_into().unwrap()) as usize;
        }
        lc += u32_at(m, lc + 4) as usize;
    }
    panic!("no LC_MAIN");
}

#[test]
fn a_runtime_call_branches_to_the_placed_export() {
    let img = image();
    let prog = link_program_for_image(cfg(vec![calls_rc_inc("_main")]), &img, BASE, PROGRAM_AT)
        .expect("link");
    let at = entry_off(&prog.macho);
    let imm26 = u64::from(u32_at(&prog.macho, at) & 0x03FF_FFFF);
    let disp = ((imm26 << 38) as i64 >> 38) * 4;
    let site = PROGRAM_AT + at as u64;
    let target = BASE + u64::from(img.export(RC_INC).unwrap().unwrap());
    assert_eq!(site.wrapping_add_signed(disp), target);
    // the forced tables are laid out; the then-twins table is not
    for (name, at) in USER_TABLE_NAMES.iter().zip(&prog.user_tables) {
        assert_eq!(at.is_some(), *name != THEN_TWINS, "{name}");
    }
}

// a module's then-twins table is the program's, read through the slot
#[test]
fn a_then_twins_table_is_reported_not_refused() {
    let img = image();
    let mut c = cfg(vec![calls_rc_inc("_main")]);
    c.vtable_globals.push(UserVtableEntry {
        sym: stand_in::<MachO>(StandIn::__torajs_then_twins),
        slot_fids: vec![None],
    });
    let prog = link_program_for_image(c, &img, BASE, PROGRAM_AT).expect("link");
    let i = USER_TABLE_NAMES
        .iter()
        .position(|n| *n == THEN_TWINS)
        .unwrap();
    assert!(prog.user_tables[i].is_some());
}

// a program global named like an export would leave the image's own
// references on the image's copy
#[test]
fn a_program_global_named_like_an_export_is_refused() {
    let img = image();
    let mut c = cfg(vec![calls_rc_inc("_main")]);
    c.data_globals.push(UserDataGlobalEntry {
        sym: program_symbol(ProgramName::Data(SsaName::data(
            &torajs_core::ssa::DataGlobal {
                name: TAIL_ARGV.into(),
                ty: torajs_core::ssa::Type::I64,
                kind: torajs_core::ssa::DataGlobalKind::Binding,
            },
        ))),
        size: 8,
        align_log2: 3,
    });
    match link_program_for_image(c, &img, BASE, PROGRAM_AT) {
        Err(ProgramLinkError::Shadows(name)) => assert_eq!(name, TAIL_ARGV),
        other => panic!("expected a shadowing refusal, got {other:?}"),
    }
}

#[test]
fn a_program_function_named_like_an_export_is_refused() {
    let img = image();
    let funcs = vec![calls_rc_inc("_main"), calls_rc_inc(RC_INC)];
    match link_program_for_image(cfg(funcs), &img, BASE, PROGRAM_AT) {
        Err(ProgramLinkError::Shadows(name)) => assert_eq!(name, RC_INC),
        other => panic!("expected a shadowing refusal, got {other:?}"),
    }
}

#[test]
fn a_program_placed_below_the_image_base_is_refused() {
    let img = image();
    let low = 0x1000;
    match link_program_for_image(cfg(vec![calls_rc_inc("_main")]), &img, BASE, low) {
        Err(ProgramLinkError::BelowImageBase(at)) => assert_eq!(at, low),
        other => panic!("expected a placement refusal, got {other:?}"),
    }
}
