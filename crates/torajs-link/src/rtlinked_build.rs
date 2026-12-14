//! Build the prelinked runtime image: every global a `torajs*` member
//! defines, plus everything those reach, laid out once through the
//! stock merge / closure / layout passes with no user code, and
//! relocated against a fixed origin. The result
//! ([`crate::rtlinked_format`]) is independent of any program: names the
//! runtime expects the program to define ([`USER_TABLE_NAMES`]) are
//! reached through GOT slots the loader fills, so text needs no
//! per-run rewrite.

use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
use torajs_codegen::frame::FrameLayout;

use crate::archive_link::{ArchiveLayout, ArchiveLayoutError, compute_archive_layout_with_merged};
use crate::archives_merge::{MergedArchives, merge_archive_indexes};
use crate::defined_extern_resolve::insert_member_syms;
use crate::exec_user_entries::UserDataGlobalEntry;
use crate::format::ObjectFormat;
use crate::isa_ops::IsaOps;
use crate::macho::write::tlv_descriptor_layout::apply_tlv_overrides;
use crate::resolve::SymTable;
use crate::rtlinked_build_encode::{ImageParts, encode_image};
use crate::rtlinked_build_regions as regions;
use crate::rtlinked_format::SEGMENT_ALIGN;
use crate::{format::MachO, link_config::LinkConfig};

/// Program-side tables the runtime reads. Each gets an 8-byte slot in
/// the image's data; every runtime reference must be a GOT load. The
/// first [`PROGRAM_ONLY_TABLES`] have no runtime copy; the rest carry
/// an empty default in the runtime, which a program's own table
/// overrides.
pub const USER_TABLES: [crate::symbol::StandIn; 7] = [
    crate::symbol::StandIn::__torajs_class_layouts,
    crate::symbol::StandIn::__torajs_n_class_layouts,
    crate::symbol::StandIn::__torajs_fn_name_table,
    crate::symbol::StandIn::__torajs_fn_name_table_count,
    crate::symbol::StandIn::__torajs_class_name_table,
    crate::symbol::StandIn::__torajs_n_class_names,
    crate::symbol::StandIn::__torajs_then_twins,
];

pub const USER_TABLE_NAMES: [&str; 7] = [
    USER_TABLES[0].macho_name(),
    USER_TABLES[1].macho_name(),
    USER_TABLES[2].macho_name(),
    USER_TABLES[3].macho_name(),
    USER_TABLES[4].macho_name(),
    USER_TABLES[5].macho_name(),
    USER_TABLES[6].macho_name(),
];

/// How many of [`USER_TABLE_NAMES`], from the front, every program
/// lays out itself.
pub const PROGRAM_ONLY_TABLES: usize = 6;

#[derive(Debug)]
pub enum RtLinkedBuildError {
    /// Merge, closure (including names nobody defines), layout or reloc
    /// failure from the stock passes.
    Layout(ArchiveLayoutError),
    /// The runtime has a shape a fixed image cannot hold.
    Unsupported(String),
}

impl From<ArchiveLayoutError> for RtLinkedBuildError {
    fn from(e: ArchiveLayoutError) -> Self {
        RtLinkedBuildError::Layout(e)
    }
}

/// Link `runtime_image` (a [`torajs_rtimage`] blob) into a prelinked
/// image whose origin is meant to sit at `preferred_base`.
pub fn build_rtlinked_image(
    runtime_image: &[u8],
    preferred_base: u64,
) -> Result<Vec<u8>, RtLinkedBuildError> {
    if !preferred_base.is_multiple_of(u64::from(SEGMENT_ALIGN)) {
        return Err(RtLinkedBuildError::Unsupported(format!(
            "preferred base {preferred_base:#x} is not {SEGMENT_ALIGN:#x}-aligned"
        )));
    }
    let merged = merge_archive_indexes(runtime_image).map_err(ArchiveLayoutError::Merge)?;
    let reals = crate::rtlinked_build_wrap::real_names(merged.symbols().map(|(n, _)| n));
    let cfg = link_cfg(
        runtime_image,
        root_fn(&roots(&merged)),
        &USER_TABLES,
        &reals,
    );
    let layout = compute_archive_layout_with_merged(&cfg, &merged, &Default::default())?;
    check_no_program_regions(&layout)?;

    let (sym_table, got_slots) = sym_tables(&layout, &merged)?;
    let origin = regions::origin(&layout);
    let mut parts = ImageParts {
        preferred_base,
        ..ImageParts::default()
    };
    let at = (origin, &IsaOps::of(cfg.format.isa()));
    regions::text(&layout, &merged, &sym_table, &got_slots, at, &mut parts)?;
    regions::data(&layout, &merged, &sym_table, origin, &mut parts)?;
    crate::rtlinked_build_tlv::tlv(&layout, &merged, &sym_table, origin, &mut parts)?;
    regions::imports(&layout, &got_slots, origin, &mut parts)?;
    parts.exports = sym_table
        .iter()
        .map(|(n, &v)| Ok((n.to_string(), regions::off(v, origin)?)))
        .collect::<Result<_, RtLinkedBuildError>>()?;
    Ok(encode_image(&parts))
}

/// Every global a `torajs*` member defines.
fn roots<'a>(merged: &MergedArchives<'a>) -> Vec<&'a str> {
    merged
        .symbols()
        .filter(|(_, s)| {
            merged
                .member(s.archive_idx, s.member_idx)
                .name
                .starts_with("torajs")
        })
        .map(|(n, _)| n)
        .collect()
}

/// One function whose relocs name every root, so the stock closure
/// walk pulls the whole runtime.
pub(crate) fn root_fn(roots: &[&str]) -> CompiledFunction {
    let relocs = roots
        .iter()
        .map(|r| Reloc {
            byte_offset: 0,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(crate::symbol::image_symbol(
                    crate::symbol::ImageName::read(r),
                )),
            },
        })
        .collect();
    CompiledFunction {
        name: crate::symbol::entry::<MachO>(),
        bytes: vec![0xC0, 0x03, 0x5F, 0xD6],
        relocs,
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

/// The `tables` names become 8-byte data globals: the closure treats
/// them as defined, and their storage is the GOT slot. `reals` are
/// defined at a placeholder address so the closure takes them as
/// defined; the image's relocs read the table [`sym_tables`] builds,
/// where each has its real address.
pub(crate) fn link_cfg(
    runtime_image: &[u8],
    root: CompiledFunction,
    tables: &[crate::symbol::StandIn],
    reals: &[String],
) -> LinkConfig<MachO> {
    let mut sym_table = SymTable::new();
    for name in reals {
        sym_table.define(
            crate::resolve::Defined::Member(crate::symbol::ImageName::read(name)),
            0,
        );
    }
    let data_globals = tables
        .iter()
        .map(|s| UserDataGlobalEntry {
            sym: crate::symbol::stand_in::<MachO>(*s),
            size: 8,
            align_log2: 3,
        })
        .collect();
    LinkConfig {
        format: MachO::ARM64,
        user_loops: Default::default(),
        funcs: vec![root],
        entry: crate::symbol::entry::<MachO>().into_symbol(),
        sym_table,
        codesign_ident: "rtlinked".into(),
        dead_strip: false,
        strip_member_symbols: true,
        elidable_sites: Vec::new(),
        guarded_stubs: Vec::new(),
        image: runtime_image.to_vec().into(),
        strings: Vec::new(),
        data_globals,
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

/// With no program, every per-program region must come out empty.
fn check_no_program_regions(layout: &ArchiveLayout) -> Result<(), RtLinkedBuildError> {
    let present = [
        ("user strings", layout.user_strings_layout.total_size != 0),
        (
            "user vtables",
            !layout.user_vtables_layout.entries.is_empty(),
        ),
        ("__DATA_CONST", layout.data_const_layout.has_data_const),
        (
            "fn name table",
            layout.data_const_layout.tables.fn_names.total_size != 0,
        ),
        (
            "class name table",
            layout.data_const_layout.tables.class_names.total_size != 0,
        ),
    ];
    match present.iter().find(|(_, p)| *p) {
        Some((what, _)) => Err(RtLinkedBuildError::Unsupported(format!(
            "{what} present in a program-free layout"
        ))),
        None => Ok(()),
    }
}

/// The runtime's vaddr table (member defined externs, import stubs,
/// TLV variables) and the user-table GOT slots, kept apart so any
/// direct reference to a user table fails as unresolved.
fn sym_tables(
    layout: &ArchiveLayout,
    merged: &MergedArchives<'_>,
) -> Result<(SymTable, SymTable), RtLinkedBuildError> {
    let mut table = SymTable::new();
    insert_member_syms(layout, &mut table);
    for (name, stub) in &layout.stub_vaddrs {
        table.define(
            crate::resolve::Defined::Member(crate::symbol::ImageName::read(name)),
            *stub,
        );
    }
    apply_tlv_overrides(layout, merged, &mut table).map_err(ArchiveLayoutError::TlvOverride)?;
    crate::rtlinked_build_wrap::apply(&mut table)?;
    let mut got_slots = SymTable::new();
    for entry in &layout.user_data_globals_layout.entries {
        got_slots.define(crate::resolve::Defined::Ours(&entry.sym), entry.vaddr);
    }
    if let Some(name) = USER_TABLE_NAMES[..PROGRAM_ONLY_TABLES].iter().find(|n| {
        crate::resolve::SymLookup::image_vaddr(&table, crate::symbol::ImageName::read(n)).is_some()
    }) {
        return Err(RtLinkedBuildError::Unsupported(format!(
            "user table {name} is also defined by the runtime"
        )));
    }
    // a runtime default (the empty then-twins table) is dropped from the
    // exports, so the runtime reads the slot; the loader points a slot
    // the program does not fill at an empty table
    for name in &USER_TABLE_NAMES[PROGRAM_ONLY_TABLES..] {
        table.retain(|k, _| k.spelled() != *name);
    }
    Ok((table, got_slots))
}
