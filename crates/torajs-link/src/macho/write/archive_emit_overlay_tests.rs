//! A program that reaches a name only an overlay of its runtime image
//! defines links again against that overlay, into the bytes a link
//! against the whole image gives, whichever pass walks the member
//! closure first; a program the default image resolves links once.

use super::archive_emit::link_to_exec_for_exit;
use super::archive_emit_retry::{link_to_exec_for_exit_over, overlay_defining};
use crate::archives_merge::ArchiveLinkError;
use crate::dead_strip_elide::{CallReplacement, ElidableSite, Guard, SiteShape};
use crate::format::MachO;
use crate::layout_types::ArchiveLayoutError;
use crate::link_config::LinkConfig;
use crate::macho::read::archive::{AR_HEADER_SIZE, AR_MAGIC};
use crate::resolve::SymTable;
use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
use torajs_codegen::frame::FrameLayout;
use torajs_rtimage::image::{build, build_overlay};

fn calls(name: &str, callees: &[&str]) -> CompiledFunction {
    let relocs = (callees.iter().enumerate())
        .map(|(i, c)| Reloc {
            byte_offset: 4 * i as u32,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(crate::symbol::test_symbol(c)),
            },
        })
        .collect();
    let mut bytes = [0x00, 0x00, 0x00, 0x94].repeat(callees.len());
    bytes.extend_from_slice(&[0xC0, 0x03, 0x5F, 0xD6]);
    CompiledFunction {
        name: crate::symbol::test_function(name),
        bytes,
        relocs,
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

fn archive(member: &str, funcs: &[CompiledFunction]) -> Vec<u8> {
    let data = crate::symbol::write_test_object(funcs);
    let mut out = AR_MAGIC.to_vec();
    let mut header = [b' '; AR_HEADER_SIZE];
    header[..member.len()].copy_from_slice(member.as_bytes());
    header[16] = b'0';
    let size = data.len().to_string();
    header[48..48 + size.len()].copy_from_slice(size.as_bytes());
    header[58..60].copy_from_slice(b"`\n");
    out.extend_from_slice(&header);
    out.extend_from_slice(&data);
    if !data.len().is_multiple_of(2) {
        out.push(0);
    }
    out
}

/// The default image (`_drain`), the whole image (it and `_opt`, which
/// calls `_drain`), and the overlay of the whole over the default.
fn images() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let a = archive("drain.o", &[calls("_drain", &[])]);
    let opt = archive("opt.o", &[calls("_opt", &["_drain"])]);
    let default = build(&[&a]).unwrap();
    let whole = build(&[&a, &opt]).unwrap();
    let overlay = build_overlay(&default, &whole).unwrap();
    (default, whole, overlay)
}

fn config(image: &[u8], callees: &[&str], shape: usize) -> LinkConfig<MachO> {
    // shape 0: dead-strip off; 1: on; 2: on, with an elidable site
    let elidable_sites = match shape {
        2 => vec![ElidableSite {
            func: crate::symbol::test_symbol("_main"),
            guard: Guard::Member {
                prefix: "torajs_x-".into(),
                ignore: Vec::new(),
            },
            shape: SiteShape::Call {
                byte_offset: 0,
                replacement: CallReplacement::Nop,
            },
        }],
        _ => Vec::new(),
    };
    LinkConfig {
        format: MachO::ARM64,
        user_loops: Default::default(),
        funcs: vec![calls("_main", callees)],
        entry: crate::symbol::test_symbol("_main"),
        sym_table: SymTable::new(),
        codesign_ident: "tora".into(),
        dead_strip: shape > 0,
        strip_member_symbols: false,
        elidable_sites,
        guarded_stubs: Vec::new(),
        image: image.to_vec().into(),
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

fn unresolved(err: ArchiveLayoutError) -> Vec<String> {
    match err {
        ArchiveLayoutError::Link(ArchiveLinkError::UnresolvedExterns { names }) => names,
        other => panic!("expected Link(UnresolvedExterns), got {other:?}"),
    }
}

#[test]
fn a_program_reaching_an_optional_name_links_as_against_the_whole_image() {
    let (default, whole, overlay) = images();
    let callees = ["_drain", "_opt"];
    for shape in 0..3 {
        let want = link_to_exec_for_exit(config(&whole, &callees, shape)).unwrap();
        let got = link_to_exec_for_exit_over(config(&default, &callees, shape), &[&overlay]);
        assert!(got.unwrap() == want, "shape {shape}");
    }
}

#[test]
fn only_the_names_no_overlay_defines_are_reported() {
    let (default, _, overlay) = images();
    let callees = ["_drain", "_opt", "_missing"];
    for shape in 0..3 {
        let err =
            link_to_exec_for_exit_over(config(&default, &callees, shape), &[&overlay]).unwrap_err();
        assert_eq!(unresolved(err), ["_missing"], "shape {shape}");
    }
}

#[test]
fn without_an_overlay_an_optional_name_stays_unresolved() {
    let (default, _, _) = images();
    for shape in 0..3 {
        // the elidable site of shape 2 is the call at 0, to `_drain`
        let cfg = config(&default, &["_drain", "_opt"], shape);
        let err = link_to_exec_for_exit_over(cfg, &[]).unwrap_err();
        assert_eq!(unresolved(err), ["_opt"], "shape {shape}");
    }
}

#[test]
fn a_program_the_default_image_resolves_links_once_against_it() {
    let (default, _, overlay) = images();
    for shape in 0..3 {
        let want = link_to_exec_for_exit(config(&default, &["_drain"], shape)).unwrap();
        let got = link_to_exec_for_exit_over(config(&default, &["_drain"], shape), &[&overlay]);
        assert!(got.unwrap() == want, "shape {shape}");
    }
}

#[test]
fn the_first_overlay_defining_every_name_is_taken() {
    let a = archive("drain.o", &[calls("_drain", &[])]);
    let one = archive("one.o", &[calls("_opt", &[])]);
    let two = archive("two.o", &[calls("_opt2", &[])]);
    let default = build(&[&a]).unwrap();
    let first = build_overlay(&default, &build(&[&a, &one]).unwrap()).unwrap();
    let all = build_overlay(&default, &build(&[&a, &one, &two]).unwrap()).unwrap();
    let overlays: [&[u8]; 2] = [&first, &all];
    let names = |ns: &[&str]| ns.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let pick = |ns: &[&str]| overlay_defining(&overlays, &names(ns)).map(<[u8]>::as_ptr);
    assert_eq!(pick(&["_opt"]), Some(first.as_ptr()));
    assert_eq!(pick(&["_opt", "_opt2"]), Some(all.as_ptr()));
    assert_eq!(pick(&["_opt2", "_drain"]), Some(all.as_ptr()));
    assert_eq!(pick(&["_ghost"]), None);
}
