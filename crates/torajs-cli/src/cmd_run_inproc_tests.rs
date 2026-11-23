//! The in-process link of a program reaching a name only an overlay of
//! the runtime image defines sends the program to a spawned run; a
//! name no image defines stays a link error. A declaration of such a
//! name sends it there before any link.

use super::{needs_overlay, references_overlay_only};
use crate::rtlinked::RTLINKED_IMAGE;
use crate::test_probe_archive::{archive, calls, overlay_defining};
use torajs_core::ssa::{Function, Module, Terminator, Type};
use torajs_link::format::{MachO, ObjectFormat};
use torajs_link::link_config::LinkConfig;
use torajs_link::rtlinked_format::RtLinkedImage;
use torajs_link::rtlinked_program::{ProgramLinkError, link_program_for_image};
use torajs_rtimage::image::{build, build_overlay};

const OPTIONAL: &str = "___torajs_optional_probe";

/// The in-process link of `_main` calling `callee`.
fn link_calling(callee: &str) -> ProgramLinkError {
    let cfg = LinkConfig {
        format: MachO::ARM64,
        user_loops: Default::default(),
        funcs: vec![calls("_main", &[callee])],
        entry: "_main".into(),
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

const DEFAULT: &str = "___torajs_default_probe";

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
fn only_a_declared_name_an_optional_archive_owns_sends_the_program_early() {
    let def = archive("def.o", DEFAULT);
    let opt = archive("opt.o", OPTIONAL);
    let default = build(&[&def]).unwrap();
    let overlay = build_overlay(&default, &build(&[&def, &opt]).unwrap()).unwrap();
    let overlays: [&[u8]; 1] = [&overlay];
    let early = |m: &Module| references_overlay_only(m, &default, &overlays);
    // the module names the C symbols without the Mach-O underscore
    let optional = &OPTIONAL[1..];
    assert!(early(&declared(&["__torajs_default_probe", optional])));
    assert!(!early(&declared(&["__torajs_default_probe"])));
    assert!(!early(&declared(&["__torajs_defined_nowhere"])));
    assert!(!early(&declared(&[])));
    // a function the program defines is no reference, whatever its name
    let mut own = Function::new(optional, Type::Void);
    let b = own.add_block();
    own.set_term(b, Terminator::Ret(None));
    assert!(!early(&Module {
        funcs: vec![own],
        ..Module::default()
    }));
    // no overlay: nothing is sent
    assert!(!references_overlay_only(
        &declared(&[optional]),
        &default,
        &[]
    ));
}
