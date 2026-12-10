//! A name no input defines fails the link with the same typed error
//! whichever pass walks the member closure first: the plain layout
//! (dead-strip off), the strip pass (dead-strip on, nothing to elide)
//! or the elide judgment's probe (dead-strip on, an elidable site).

use super::archive_emit::{link_to_exec_for_exit, link_to_exec_with_archives};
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

const BL_PLACEHOLDER: [u8; 4] = [0x00, 0x00, 0x00, 0x94];
const RET_BYTES: [u8; 4] = [0xC0, 0x03, 0x5F, 0xD6];

fn short_name_archive(name: &str, data: &[u8]) -> Vec<u8> {
    let mut archive: Vec<u8> = Vec::new();
    archive.extend_from_slice(AR_MAGIC);
    let mut header = [b' '; AR_HEADER_SIZE];
    header[..name.len()].copy_from_slice(name.as_bytes());
    header[16] = b'0';
    let size = format!("{}", data.len());
    header[48..48 + size.len()].copy_from_slice(size.as_bytes());
    header[58] = b'`';
    header[59] = b'\n';
    archive.extend_from_slice(&header);
    archive.extend_from_slice(data);
    if !data.len().is_multiple_of(2) {
        archive.push(0);
    }
    archive
}

fn calls(name: &str, callees: &[&str]) -> CompiledFunction {
    let mut bytes = Vec::new();
    let mut relocs = Vec::new();
    for c in callees {
        relocs.push(Reloc {
            byte_offset: bytes.len() as u32,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(crate::symbol::test_symbol(c)),
            },
        });
        bytes.extend_from_slice(&BL_PLACEHOLDER);
    }
    bytes.extend_from_slice(&RET_BYTES);
    CompiledFunction {
        name: crate::symbol::test_function(name),
        bytes,
        relocs,
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

/// `_main` calls the archive's `_drain` (at 0) and `_missing` (at 4),
/// which nothing defines.
fn config(dead_strip: bool, elidable_sites: Vec<ElidableSite>) -> LinkConfig<MachO> {
    let drain = crate::symbol::write_test_object(&[calls("_drain", &[])]);
    let archive = short_name_archive("drain.o", &drain);
    LinkConfig {
        format: MachO::ARM64,
        user_loops: Default::default(),
        funcs: vec![calls("_main", &["_drain", "_missing"])],
        entry: crate::symbol::test_symbol("_main"),
        sym_table: SymTable::new(),
        codesign_ident: "tora".into(),
        dead_strip,
        strip_member_symbols: false,
        elidable_sites,
        guarded_stubs: Vec::new(),
        image: torajs_rtimage::image::build(&[archive.as_slice()])
            .unwrap()
            .into(),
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

fn drain_site() -> ElidableSite {
    ElidableSite {
        func: crate::symbol::test_symbol("_main"),
        guard: Guard::Member {
            prefix: "torajs_x-".into(),
            ignore: Vec::new(),
        },
        shape: SiteShape::Call {
            byte_offset: 0,
            replacement: CallReplacement::Nop,
        },
    }
}

fn unresolved(err: ArchiveLayoutError) -> Vec<String> {
    match err {
        ArchiveLayoutError::Link(ArchiveLinkError::UnresolvedExterns { names }) => names,
        other => panic!("expected Link(UnresolvedExterns), got {other:?}"),
    }
}

fn both_entries(cfg: LinkConfig<MachO>) -> [Vec<String>; 2] {
    let borrowed = unresolved(link_to_exec_with_archives(&cfg).unwrap_err());
    let owned = unresolved(link_to_exec_for_exit(cfg).unwrap_err());
    [borrowed, owned]
}

#[test]
fn every_closure_pass_names_the_missing_symbol_the_same_way() {
    let want = vec!["_missing".to_string()];
    let configs = [
        ("dead-strip off", config(false, Vec::new())),
        ("dead-strip on", config(true, Vec::new())),
        (
            "dead-strip on, elidable site",
            config(true, vec![drain_site()]),
        ),
    ];
    for (what, cfg) in configs {
        for names in both_entries(cfg) {
            assert_eq!(names, want, "{what}");
        }
    }
}
