//! The in-process link of a program reaching a name only an overlay of
//! the runtime image defines sends the program to a spawned run; a
//! name no image defines stays a link error. A declaration whose name
//! carries an optional library's symbol prefix sends it there before
//! any link; a name the prefixes miss still gets there after the link.

use super::{needs_overlay, references_optional};
use crate::rtlinked::RTLINKED_IMAGE;
use crate::test_probe_archive::{calls, overlay_defining};
use torajs_core::ssa::{Function, Module, Terminator, Type};
use torajs_link::format::{MachO, ObjectFormat};
use torajs_link::link_config::LinkConfig;
use torajs_link::rtlinked_format::RtLinkedImage;
use torajs_link::rtlinked_program::{ProgramLinkError, link_program_for_image};
use torajs_runtime_image::OPTIONAL_FEATURES;

const OPTIONAL: &str = "___torajs_optional_probe";

/// [`calls`] as the link takes it: `_main` calling `callees`.
fn link_calls(callees: &[&str]) -> torajs_link::symbol::lt::CompiledFunction {
    let f = calls("_main", callees);
    torajs_link::symbol::lt::CompiledFunction {
        name: torajs_link::symbol::entry::<MachO>(),
        bytes: f.bytes,
        relocs: (callees.iter().enumerate())
            .map(|(i, c)| torajs_link::symbol::lt::Reloc {
                byte_offset: 4 * i as u32,
                kind: torajs_link::symbol::lt::RelocKind::CallSite {
                    target: torajs_link::symbol::lt::CallTarget::Extern(
                        torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>(c),
                    ),
                },
            })
            .collect(),
        frame: f.frame,
        exported: f.exported,
    }
}

/// The in-process link of `_main` calling `callee`.
fn link_calling(callee: &str) -> ProgramLinkError {
    let cfg = LinkConfig {
        format: MachO::ARM64,
        user_loops: Default::default(),
        funcs: vec![link_calls(&[callee])],
        entry: torajs_link::symbol::entry::<MachO>().symbol().clone(),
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
    };
    let img = RtLinkedImage::parse(RTLINKED_IMAGE).unwrap();
    let program_at = MachO::IMAGE_BASE + (1 << 32);
    link_program_for_image(cfg, &img, program_at + (64 << 20), program_at).unwrap_err()
}

#[test]
fn only_a_name_an_overlay_defines_sends_the_program_to_a_spawned_run() {
    let overlay = overlay_defining(OPTIONAL);
    let overlays: [&[u8]; 1] = [&overlay];
    let optional = link_calling(OPTIONAL);
    assert!(needs_overlay(&optional, &overlays), "{optional:?}");
    let missing = link_calling("___torajs_defined_nowhere");
    assert!(!needs_overlay(&missing, &overlays), "{missing:?}");
    // the overlay table tr embeds is empty: nothing is sent
    assert!(!needs_overlay(&optional, &[]));
    assert!(!needs_overlay(
        &ProgramLinkError::BelowImageBase(0),
        &overlays
    ));
}

fn declared(names: &[&str]) -> Module {
    Module {
        funcs: names
            .iter()
            .map(|n| Function::new(*n, Type::Void))
            .collect(),
        ..Module::default()
    }
}

#[test]
fn only_a_declared_name_with_an_optional_prefix_sends_the_program_early() {
    let early = |m: &Module| references_optional(m, OPTIONAL_FEATURES);
    // the module names the C symbols without the Mach-O underscore
    assert!(early(&declared(&["__torajs_print", "__torajs_flate_init"])));
    assert!(early(&declared(&["__torajs_sab_new"])));
    assert!(!early(&declared(&["__torajs_print"])));
    assert!(!early(&declared(&[])));
    // a prefix only counts at the start of the name
    assert!(!early(&declared(&["my__torajs_flate_init"])));
    // a function the program defines is no reference, whatever its name
    let mut own = Function::new("__torajs_flate_init", Type::Void);
    let b = own.add_block();
    own.set_term(b, Terminator::Ret(None));
    assert!(!early(&Module {
        funcs: vec![own],
        ..Module::default()
    }));
}

#[test]
fn a_missed_prediction_still_reaches_the_spawned_run() {
    // a name an overlay defines that no registered prefix covers: the
    // early test misses it, and the failed in-process link sends the
    // program to the spawned run instead of reporting a link error
    let c_name = &OPTIONAL[1..];
    assert!(!references_optional(
        &declared(&[c_name]),
        OPTIONAL_FEATURES
    ));
    let overlay = overlay_defining(OPTIONAL);
    let err = link_calling(OPTIONAL);
    assert!(needs_overlay(&err, &[&overlay]), "{err:?}");
}
