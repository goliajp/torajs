//! The in-process link of a program reaching a name only an overlay of
//! the runtime image defines sends the program to a spawned run; a
//! name no image defines stays a link error.

use super::needs_overlay;
use crate::rtlinked::RTLINKED_IMAGE;
use torajs_codegen::CompiledFunction;
use torajs_codegen::frame::FrameLayout;
use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};
use torajs_link::format::{MachO, ObjectFormat};
use torajs_link::link_config::LinkConfig;
use torajs_link::rtlinked_format::RtLinkedImage;
use torajs_link::rtlinked_program::{ProgramLinkError, link_program_for_image};
use torajs_rtimage::archive::{AR_HEADER_SIZE, AR_MAGIC};
use torajs_rtimage::image::{build, build_overlay};

const OPTIONAL: &str = "___torajs_optional_probe";

/// `name`: one `bl` to each of `callees`, then `ret`.
fn calls(name: &str, callees: &[&str]) -> CompiledFunction {
    let relocs = (callees.iter().enumerate())
        .map(|(i, c)| Reloc {
            byte_offset: 4 * i as u32,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern((*c).into()),
            },
        })
        .collect();
    let mut bytes = [0x00, 0x00, 0x00, 0x94].repeat(callees.len());
    bytes.extend_from_slice(&[0xC0, 0x03, 0x5F, 0xD6]);
    CompiledFunction {
        name: name.into(),
        bytes,
        relocs,
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

/// The overlay of an image defining [`OPTIONAL`] over an empty one.
fn overlay() -> Vec<u8> {
    let data = torajs_obj::write_object(&[calls(OPTIONAL, &[])]);
    let mut archive = AR_MAGIC.to_vec();
    let mut header = [b' '; AR_HEADER_SIZE];
    header[..5].copy_from_slice(b"opt.o");
    header[16] = b'0';
    let size = data.len().to_string();
    header[48..48 + size.len()].copy_from_slice(size.as_bytes());
    header[58..60].copy_from_slice(b"`\n");
    archive.extend_from_slice(&header);
    archive.extend_from_slice(&data);
    if !data.len().is_multiple_of(2) {
        archive.push(0);
    }
    build_overlay(&build(&[]).unwrap(), &build(&[&archive]).unwrap()).unwrap()
}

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
    let overlay = overlay();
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
