//! Archive-aware layout pass (S7-C3). Extends the baseline layout
//! (`exec.rs::compute_layout`, built only in tests)
//! with `.o`-member integration so each required member's __text
//! concatenates after user fns + its defined externs flatten into
//! LC_SYMTAB. Pipeline: `cfg.archives` → `merge_archive_indexes` →
//! `compute_required_members` → per-member parse → [`ArchiveLayout`].
//!
//! 2026-07-03 fn-debt decomp: the 428-LOC `compute_archive_layout`
//! body split into three phase fns — [`compute_text_region_plan`] /
//! [`compute_data_region_plan`] / [`compute_linkedit_plan`] — with
//! carrier structs; this fn keeps input scanning, per-fn/member
//! vaddr pinning, symtab sizing, and the final assembly.

use torajs_macho::NLIST_64_SIZE;

use crate::archive_link_extra_syms::collect_extra_defined_syms;
use crate::archive_link_member_scan::{MemberScanLayouts, scan_member_text_and_symbols};
use crate::archives_merge::{
    MergedArchives, RequiredMembers, compute_required_members_cached, merge_archive_indexes,
};
use crate::dead_strip_reach_cache::ReachCache;
use crate::dead_strip_repack::DeadRows;
pub use crate::layout_types::{ArchiveLayout, ArchiveLayoutError, MemberLayout};
use crate::macho::read::member_obj::symtab_lc_error;
use crate::macho::read::member_symtab_list::MemberSymtabList;
pub use crate::macho::read::member_text::{MemberTextError, parse_member_text_section};
use crate::macho::write::archive_emit_lcs::symtab_rows;
use crate::macho::write::archive_layout_data::compute_data_region_plan;
use crate::macho::write::archive_layout_linkedit::compute_linkedit_plan;
use crate::macho::write::archive_layout_text::compute_text_region_plan;
use crate::macho::write::data_section_layout::DataSectionLayout;
use crate::{format::ObjectFormat, link_config::LinkConfig};

pub(crate) fn round_up_to(value: u64, align: u64) -> u64 {
    debug_assert!(align.is_power_of_two());
    (value + align - 1) & !(align - 1)
}

/// Per-member `__DATA,*` placement slice (empty when the member has
/// no data sections — pre-2e behaviour).
pub(crate) fn member_data_layouts(layout: &ArchiveLayout, m_idx: usize) -> &[DataSectionLayout] {
    layout
        .data_non_text_layouts
        .get(m_idx)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// File + virtual layout for a `LinkConfig` against its runtime
/// image. An image of no archives mirrors `exec.rs::compute_layout`
/// with an empty `member_layouts`.
pub fn compute_archive_layout<F: ObjectFormat>(
    cfg: &LinkConfig<F>,
) -> Result<ArchiveLayout, ArchiveLayoutError> {
    let merged = merge_archive_indexes(&cfg.image).map_err(ArchiveLayoutError::Merge)?;
    compute_archive_layout_with_merged(cfg, &merged, &DeadRows::new())
}

/// Layout against an already-merged archive index. The emit driver
/// merges once and shares the result between layout and emit — the
/// double `merge_archive_indexes` (full archive + per-member symtab
/// re-parse) was ~23ms/case, ~1/3 of the link wall.
pub fn compute_archive_layout_with_merged<F: ObjectFormat>(
    cfg: &LinkConfig<F>,
    merged: &MergedArchives<'_>,
    dead_rows: &DeadRows,
) -> Result<ArchiveLayout, ArchiveLayoutError> {
    let mut cache = ReachCache::default();
    compute_archive_layout_with_required(cfg, merged, dead_rows, None, &mut cache)
}

/// [`compute_archive_layout_with_merged`] given the member closure of
/// `cfg` over `merged` when the caller already walked it.
pub(crate) fn compute_archive_layout_with_required<'a, F: ObjectFormat>(
    cfg: &LinkConfig<F>,
    merged: &MergedArchives<'a>,
    dead_rows: &DeadRows,
    required: Option<RequiredMembers>,
    cache: &mut ReachCache<'a>,
) -> Result<ArchiveLayout, ArchiveLayoutError> {
    let required = match required {
        Some(r) => r,
        None => {
            let extra = collect_extra_defined_syms(cfg);
            compute_required_members_cached(&cfg.funcs, merged, &extra, cache)
                .map_err(ArchiveLayoutError::Link)?
        }
    };

    // S2 dead-strip blade 1 — accounting only, env-gated, no effect
    // on the emitted binary (RFC 20260824-s2-dead-strip).
    if std::env::var_os("TORAJS_LINK_DEADSTRIP_DIAG").is_some() {
        let extra = collect_extra_defined_syms(cfg);
        crate::dead_strip_diag::report(cfg, merged, &required, &extra, cache);
    }

    // Sort member keys for reproducible layout.
    let mut member_keys: Vec<(usize, usize)> = required.members.iter().copied().collect();
    member_keys.sort();

    let MemberScanLayouts {
        text_sizes: member_text_sizes,
        defined_syms: mut member_defined_syms,
    } = scan_member_text_and_symbols(merged, &member_keys, cfg.format.isa())?;

    // Entry must be a user fn — member fns can be called, not entry.
    let entry_idx = cfg
        .funcs
        .iter()
        .position(|f| *f.name.symbol() == cfg.entry)
        .ok_or_else(|| ArchiveLayoutError::EntryNotInUserFuncs {
            entry: cfg.entry.to_string(),
        })?;

    let mut tp =
        compute_text_region_plan(cfg, &required, merged, &member_keys, &member_text_sizes)?;
    let dp = compute_data_region_plan(cfg, &required, merged, &member_keys, &tp)?;

    // Per-user-func vaddrs.
    let text_base = F::IMAGE_BASE + u64::from(tp.text_file_offset);
    let fn_vaddrs: Vec<u64> = tp
        .text_placement
        .user
        .iter()
        .map(|&off| text_base + u64::from(off))
        .collect();
    let entry_file_offset = tp.text_file_offset
        + (fn_vaddrs[entry_idx] - F::IMAGE_BASE - u64::from(tp.text_file_offset)) as u32;

    // Per-member __text pinning, ahead of the user funcs.
    let mut member_layouts: Vec<MemberLayout> = Vec::with_capacity(member_keys.len());
    for (i, &key) in member_keys.iter().enumerate() {
        let off = tp.text_placement.members[i];
        let symtab = if cfg.strip_member_symbols {
            MemberSymtabList::default()
        } else {
            listed_symbols(merged, dead_rows, key)?
        };
        member_layouts.push(MemberLayout {
            key,
            text_size: member_text_sizes[i],
            file_offset: tp.text_file_offset + off,
            vaddr: text_base + u64::from(off),
            defined_syms: std::mem::take(&mut member_defined_syms[i]),
            symtab,
            non_text_sections: Vec::new(),
        });
    }

    // SD-4c-prereq-c — populate per-member non_text_sections from the
    // pre-computed layout (the region size + offsets were folded into
    // text_size up top so stubs_file_offset / text_vmsize landed at
    // the right values automatically).
    for (i, layouts) in std::mem::take(&mut tp.non_text_per_member)
        .into_iter()
        .enumerate()
    {
        member_layouts[i].non_text_sections = layouts;
    }

    // nsyms = user fn count + sum(member defined syms); the member
    // half is dropped under `strip_member_symbols` (the rows are
    // artifact mass only — dyld never reads them).
    let user_nsyms = symtab_rows(cfg).count() as u32;
    let member_nsyms: u32 = if cfg.strip_member_symbols {
        0
    } else {
        member_layouts
            .iter()
            .map(|m| (m.symtab.locals.len() + m.symtab.externs.len()) as u32)
            .sum()
    };
    let nsyms = user_nsyms + member_nsyms;

    let nlist_size = nsyms * NLIST_64_SIZE;
    let symoff = dp.linkedit_file_offset;
    let stroff = symoff + nlist_size;

    // strtab: "\0" + user fn names + member defined-sym names.
    let mut strsize: u32 = 1;
    for (_, f) in symtab_rows(cfg) {
        strsize += f.name.spelled().len() as u32 + 1;
    }
    if !cfg.strip_member_symbols {
        for m in &member_layouts {
            for (name, _, _) in m.symtab.locals.iter().chain(&m.symtab.externs) {
                strsize += name.len() as u32 + 1;
            }
        }
    }

    let lp = compute_linkedit_plan(cfg, &required, &tp, &dp, &fn_vaddrs, stroff, strsize);

    Ok(ArchiveLayout {
        text_file_offset: tp.text_file_offset,
        text_size: tp.text_size,
        text_vmaddr: F::IMAGE_BASE,
        text_vmsize: tp.text_vmsize,
        linkedit_file_offset: dp.linkedit_file_offset,
        linkedit_vmaddr: dp.linkedit_vmaddr,
        linkedit_vmsize: lp.linkedit_vmsize,
        symoff,
        stroff,
        total_size: lp.total_size,
        nsyms,
        strsize,
        entry_file_offset,
        fn_vaddrs,
        member_layouts,
        codesign_dataoff: lp.codesign_dataoff,
        codesign_datasize: lp.codesign_datasize,
        dyld_imports: required.dyld_imports,
        has_dyld: tp.has_dyld,
        stubs_section_vaddr: dp.stubs_section_vaddr,
        stubs_section_size: tp.stubs_section_size,
        stubs_file_offset: tp.stubs_file_offset,
        la_ptr_section_vaddr: dp.la_ptr_section_vaddr,
        la_ptr_section_size: tp.la_ptr_section_size,
        la_ptr_file_offset: dp.data_file_offset,
        data_vmsize: dp.data_vmsize,
        data_filesize: dp.data_filesize,
        data_vmaddr: dp.data_vmaddr,
        stub_vaddrs: dp.stub_vaddrs,
        chained_fixups_blob: lp.chained_fixups_blob,
        chained_fixups_dataoff: lp.chained_fixups_dataoff,
        chained_fixups_datasize: lp.chained_fixups_datasize,
        la_ptr_slot_values: lp.la_ptr_slot_values,
        non_text_region_file_offset: tp.non_text_region_file_offset,
        non_text_region_size: tp.non_text_region_size,
        data_non_text_layouts: dp.data_non_text_layouts,
        data_merged_sections: dp.data_merged_sections,
        got: dp.got,
        data_non_text_file_offset: dp.data_non_text_file_offset,
        data_non_text_file_size: dp.data_non_text_file_size,
        data_non_text_zerofill_vmsize: dp.data_non_text_zerofill_vmsize,
        tlv_descriptors: dp.tlv_descriptors,
        tlv_thunk_link_values: lp.tlv_thunk_link_values,
        user_strings_layout: tp.user_strings_layout,
        user_strings_payload: tp.user_strings_payload,
        user_data_globals_layout: dp.user_data_globals_layout,
        user_vtables_layout: tp.user_vtables_layout,
        data_const_layout: dp.data_const_layout,
        text_rebase_link_values: lp.text_rebase_link_values,
        fn_name_rebase_target_count: lp.fn_name_rebase_target_count,
        class_name_rebase_target_count: lp.class_name_rebase_target_count,
        baked_regex_rebase_target_count: lp.baked_regex_rebase_target_count,
    })
}

/// The rows `LC_SYMTAB` lists for member `key`.
fn listed_symbols(
    merged: &MergedArchives<'_>,
    dead_rows: &DeadRows,
    key: (usize, usize),
) -> Result<MemberSymtabList, ArchiveLayoutError> {
    let dead = dead_rows.get(&key).map_or(&[][..], Vec::as_slice);
    let symtab_err = |err| ArchiveLayoutError::MemberSymtab {
        archive_idx: key.0,
        member_idx: key.1,
        err,
    };
    let obj = merged
        .obj(key.0, key.1)
        .map_err(|e| symtab_err(symtab_lc_error(e)))?;
    obj.list_symbols(dead).map_err(symtab_err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archives_merge::ArchiveLinkError;
    use crate::format::MachO;
    use crate::isa_arm64::STUB_SIZE;
    use crate::macho::read::archive::{AR_HEADER_SIZE, AR_MAGIC};
    use crate::macho::write::stubs::LA_PTR_SLOT_SIZE;
    use crate::resolve::SymTable;
    use crate::symbol::lt::CompiledFunction;
    use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
    use torajs_codegen::frame::FrameLayout;

    const BL_PLACEHOLDER: [u8; 4] = [0x00, 0x00, 0x00, 0x94];
    const RET_BYTES: [u8; 4] = [0xC0, 0x03, 0x5F, 0xD6];

    fn build_short_name_archive(name: &str, data: &[u8]) -> Vec<u8> {
        assert!(name.len() <= 16);
        let mut archive: Vec<u8> = Vec::new();
        archive.extend_from_slice(AR_MAGIC);
        let mut header = [b' '; AR_HEADER_SIZE];
        header[..name.len()].copy_from_slice(name.as_bytes());
        header[16] = b'0';
        let size_str = format!("{}", data.len());
        header[48..48 + size_str.len()].copy_from_slice(size_str.as_bytes());
        header[58] = b'`';
        header[59] = b'\n';
        archive.extend_from_slice(&header);
        archive.extend_from_slice(data);
        if !data.len().is_multiple_of(2) {
            archive.push(0);
        }
        archive
    }

    fn fn_with_extern_calls(name: &str, extern_names: &[&str]) -> CompiledFunction {
        let mut bytes: Vec<u8> = Vec::new();
        let mut relocs: Vec<Reloc> = Vec::new();
        for ext in extern_names {
            let byte_offset = bytes.len() as u32;
            bytes.extend_from_slice(&BL_PLACEHOLDER);
            relocs.push(Reloc {
                byte_offset,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern(crate::symbol::test_symbol(ext)),
                },
            });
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

    fn fn_leaf(name: &str) -> CompiledFunction {
        CompiledFunction {
            name: crate::symbol::test_function(name),
            bytes: RET_BYTES.to_vec(),
            relocs: Vec::new(),
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    /// Parsing a synthetic `.o` should surface the `__TEXT,__text`
    /// size as the sum of the wrapped fn's byte length.
    #[test]
    fn parse_member_text_section_round_trips() {
        let foo = fn_leaf("_foo");
        let obj = crate::symbol::write_test_object(std::slice::from_ref(&foo));
        let archive = build_short_name_archive("a.o", &obj);
        let members = crate::macho::read::archive::parse_archive(&archive).unwrap();
        let (offset, size) = parse_member_text_section(&members[0]).unwrap();
        assert!(offset >= 32, "text offset must be past Mach-O header");
        assert_eq!(size as usize, foo.bytes.len());
    }

    /// Pure-user-funcs layout (empty `cfg.archives`) must produce
    /// numbers byte-identical to `exec.rs::compute_layout` for the
    /// shared fields. Validates the wrapper doesn't perturb the
    /// baseline.
    #[test]
    fn empty_archives_layout_matches_exec_baseline() {
        let main = fn_leaf("_main");
        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main],
            entry: crate::symbol::test_symbol("_main"),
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
        };
        let layout = compute_archive_layout(&cfg).unwrap();
        let base = crate::macho::write::exec::compute_layout(&cfg);
        assert_eq!(layout.text_file_offset, base.text_file_offset);
        assert_eq!(layout.text_size, base.text_size);
        assert_eq!(layout.text_vmsize, base.text_vmsize);
        assert_eq!(layout.linkedit_file_offset, base.linkedit_file_offset);
        assert_eq!(layout.nsyms, base.nsyms);
        assert_eq!(layout.strsize, base.strsize);
        assert_eq!(layout.total_size, base.total_size);
        assert_eq!(layout.fn_vaddrs, base.fn_vaddrs);
        assert!(layout.member_layouts.is_empty());
        // SD-2a — empty dyld_imports leaves the new stubs/la_ptr
        // fields zero/empty so the rest of the emit path stays
        // byte-identical to SD-1.
        assert!(layout.dyld_imports.is_empty());
        assert_eq!(layout.stubs_section_vaddr, 0);
        assert_eq!(layout.stubs_section_size, 0);
        assert_eq!(layout.la_ptr_section_vaddr, 0);
        assert_eq!(layout.la_ptr_section_size, 0);
        assert_eq!(layout.data_vmsize, 0);
        assert_eq!(layout.data_vmaddr, 0);
        assert!(layout.stub_vaddrs.is_empty());
    }

    /// SD-2a — a user fn calling a libSystem-resolved extern
    /// (`_malloc`) must show up in `dyld_imports`, populate the
    /// `__TEXT,__stubs` + `__DATA,__la_symbol_ptr` section fields,
    /// and grow `text_vmsize` / `linkedit_file_offset` to make
    /// room for the new sections + segment.
    #[test]
    fn layout_populates_dyld_stubs_when_libsystem_referenced() {
        let main = fn_with_extern_calls("_main", &["_malloc"]);
        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main.clone()],
            entry: crate::symbol::test_symbol("_main"),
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
        };
        let layout = compute_archive_layout(&cfg).unwrap();
        assert_eq!(layout.dyld_imports.len(), 1);
        assert!(layout.dyld_imports.contains_key("_malloc"));

        // Stubs section + slot section non-zero, sized to the
        // single import.
        assert_eq!(layout.stubs_section_size, STUB_SIZE);
        assert_eq!(layout.la_ptr_section_size, LA_PTR_SLOT_SIZE);

        // Stubs land right after the user __text.
        assert_eq!(
            u64::from(layout.stubs_file_offset),
            u64::from(layout.text_file_offset) + u64::from(layout.text_size),
        );
        assert_eq!(
            layout.stubs_section_vaddr,
            MachO::IMAGE_BASE + u64::from(layout.stubs_file_offset),
        );

        // __DATA segment follows the page-aligned end of __TEXT.
        assert_eq!(layout.data_vmaddr, MachO::IMAGE_BASE + layout.text_vmsize);
        assert_eq!(layout.la_ptr_section_vaddr, layout.data_vmaddr);
        assert!(layout.data_vmsize >= MachO::PAGE);
        assert!(layout.data_vmsize.is_multiple_of(MachO::PAGE));

        // __LINKEDIT follows __DATA, not __TEXT.
        assert_eq!(
            u64::from(layout.linkedit_file_offset),
            layout.text_vmsize + layout.data_vmsize,
        );

        // stub_vaddrs map populated for SD-2b's effective sym
        // table extension.
        assert_eq!(layout.stub_vaddrs.len(), 1);
        assert_eq!(
            layout.stub_vaddrs.get("_malloc").copied(),
            Some(layout.stubs_section_vaddr),
        );
    }

    /// SD-2a — multiple imports stride correctly through both the
    /// `__stubs` section and the `__la_symbol_ptr` slot table.
    /// Both sections are emitted in `BTreeSet` (sorted-by-name)
    /// order so byte output is reproducible across runs.
    #[test]
    fn layout_strides_stub_vaddrs_per_import() {
        let main = fn_with_extern_calls("_main", &["_malloc", "_free", "_pthread_create"]);
        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main],
            entry: crate::symbol::test_symbol("_main"),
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
        };
        let layout = compute_archive_layout(&cfg).unwrap();
        assert_eq!(layout.dyld_imports.len(), 3);
        assert_eq!(layout.stubs_section_size, 3 * STUB_SIZE);
        assert_eq!(layout.la_ptr_section_size, 3 * LA_PTR_SLOT_SIZE);
        // BTreeSet iter is sorted-by-name → _free < _malloc < _pthread_create.
        let names: Vec<&String> = layout.stub_vaddrs.keys().collect();
        assert_eq!(names, vec!["_free", "_malloc", "_pthread_create"]);
        let stride_zero = layout.stub_vaddrs["_free"];
        let stride_one = layout.stub_vaddrs["_malloc"];
        let stride_two = layout.stub_vaddrs["_pthread_create"];
        assert_eq!(stride_zero, layout.stubs_section_vaddr);
        assert_eq!(stride_one, stride_zero + STUB_SIZE);
        assert_eq!(stride_two, stride_zero + 2 * STUB_SIZE);
    }

    /// `_main` calls `_foo` extern; archive contains `_foo`.
    /// Layout must:
    ///   - place `_main` at MachO::IMAGE_BASE + text_file_offset
    ///   - place the integrated member directly after `_main`
    ///   - report a `text_size` covering both user fn + member
    ///   - count the member's defined-extern in `nsyms`
    ///   - include `_foo` in the strtab size budget
    #[test]
    fn layout_includes_integrated_member() {
        let foo = fn_leaf("_foo");
        let archive = build_short_name_archive(
            "a.o",
            &crate::symbol::write_test_object(std::slice::from_ref(&foo)),
        );
        let main = fn_with_extern_calls("_main", &["_foo"]);
        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main.clone()],
            entry: crate::symbol::test_symbol("_main"),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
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
        };
        let layout = compute_archive_layout(&cfg).unwrap();

        assert_eq!(layout.member_layouts.len(), 1);
        let m = &layout.member_layouts[0];
        assert_eq!(m.key, (0, 0));
        assert_eq!(m.text_size as usize, foo.bytes.len());

        // The member opens __text; _main starts on the first fetch-line
        // boundary past the member's bytes.
        let align = crate::isa_arm64::TEXT_FN_ALIGN;
        assert_eq!(
            m.vaddr,
            MachO::IMAGE_BASE + u64::from(layout.text_file_offset)
        );
        assert_eq!(m.file_offset, layout.text_file_offset);
        let main_off = (foo.bytes.len() as u32).next_multiple_of(align);
        assert_eq!(layout.fn_vaddrs[0], m.vaddr + u64::from(main_off));

        // text_size = member fn + pad + user fn.
        assert_eq!(layout.text_size, main_off + main.bytes.len() as u32);

        // nsyms = 1 (_main) + 1 (_foo) = 2.
        assert_eq!(layout.nsyms, 2);
        // strsize covers "\0" + "_main\0" + "_foo\0" = 1 + 6 + 5 = 12.
        assert_eq!(
            layout.strsize,
            1 + (main.name.spelled().len() as u32 + 1) + 5
        );

        // member_defined_syms contains _foo at n_value 0 (foo is
        // the only fn in its .o so it lands at section-offset 0).
        assert_eq!(m.defined_syms.len(), 1);
        assert_eq!(m.defined_syms[0].0, "_foo");
        assert_eq!(m.defined_syms[0].1, 0);
    }

    /// Same link under `strip_member_symbols`: the member still
    /// integrates (text unchanged) but contributes no symtab row —
    /// nsyms / strsize budget only the user fn.
    #[test]
    fn layout_strips_member_symbols() {
        let foo = fn_leaf("_foo");
        let archive = build_short_name_archive(
            "a.o",
            &crate::symbol::write_test_object(std::slice::from_ref(&foo)),
        );
        let main = fn_with_extern_calls("_main", &["_foo"]);
        let mut cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main.clone()],
            entry: crate::symbol::test_symbol("_main"),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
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
        };
        let full = compute_archive_layout(&cfg).unwrap();
        cfg.strip_member_symbols = true;
        let stripped = compute_archive_layout(&cfg).unwrap();

        assert_eq!(stripped.text_size, full.text_size);
        assert_eq!(stripped.member_layouts.len(), 1);
        assert_eq!(stripped.nsyms, 1);
        assert_eq!(stripped.strsize, 1 + (main.name.spelled().len() as u32 + 1));
        assert_eq!(full.nsyms - stripped.nsyms, 1);
        assert_eq!(full.strsize - stripped.strsize, 5);
        // The saving lands in __LINKEDIT: one nlist row + "_foo\0"
        // (codesign / alignment pads may move with it).
        assert!(full.total_size - stripped.total_size >= NLIST_64_SIZE + 5);
    }

    /// An extern-declaration slot (empty bytes, reserved so FuncIds
    /// stay stable) owns no symtab row in either policy.
    #[test]
    fn declaration_slots_get_no_symtab_row() {
        let decl = CompiledFunction {
            name: crate::symbol::test_function("__torajs_decl"),
            bytes: Vec::new(),
            relocs: Vec::new(),
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        };
        let main = fn_leaf("_main");
        let mut cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main.clone(), decl],
            entry: crate::symbol::test_symbol("_main"),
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
        };
        for strip in [false, true] {
            cfg.strip_member_symbols = strip;
            let layout = compute_archive_layout(&cfg).unwrap();
            assert_eq!(layout.nsyms, 1);
            assert_eq!(layout.strsize, 1 + (main.name.spelled().len() as u32 + 1));
            assert_eq!(layout.fn_vaddrs.len(), 2);
        }
    }

    /// Transitive integration: `_main → _foo → _bar`, each in
    /// its own archive member. Layout must list both members in
    /// `member_layouts`, in sorted (archive_idx, member_idx)
    /// order, with cumulative vaddrs.
    #[test]
    fn layout_integrates_transitive_chain() {
        let foo = fn_with_extern_calls("_foo", &["_bar"]);
        let bar = fn_leaf("_bar");
        let archive_a = build_short_name_archive(
            "a.o",
            &crate::symbol::write_test_object(std::slice::from_ref(&foo)),
        );
        let archive_b = build_short_name_archive(
            "b.o",
            &crate::symbol::write_test_object(std::slice::from_ref(&bar)),
        );
        let main = fn_with_extern_calls("_main", &["_foo"]);
        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main.clone()],
            entry: crate::symbol::test_symbol("_main"),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[archive_a.as_slice(), archive_b.as_slice()])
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
        };
        let layout = compute_archive_layout(&cfg).unwrap();

        assert_eq!(layout.member_layouts.len(), 2);
        // Members sorted by (archive_idx, member_idx).
        assert_eq!(layout.member_layouts[0].key, (0, 0));
        assert_eq!(layout.member_layouts[1].key, (1, 0));

        // foo → bar → main, each on the next fetch-line boundary.
        let align = u64::from(crate::isa_arm64::TEXT_FN_ALIGN);
        let m0 = &layout.member_layouts[0];
        let m1 = &layout.member_layouts[1];
        assert_eq!(m0.vaddr % align, 0);
        assert_eq!(
            m1.vaddr,
            (m0.vaddr + m0.text_size as u64).next_multiple_of(align),
        );
        assert_eq!(
            layout.fn_vaddrs[0],
            (m1.vaddr + m1.text_size as u64).next_multiple_of(align),
        );
    }

    /// Unresolved extern bubbles up as `ArchiveLayoutError::Link`
    /// (typed) rather than panicking — production callers can
    /// surface the missing-library message.
    #[test]
    fn unresolved_extern_returns_typed_error() {
        let main = fn_with_extern_calls("_main", &["_missing"]);
        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main],
            entry: crate::symbol::test_symbol("_main"),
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
        };
        let err = compute_archive_layout(&cfg).unwrap_err();
        match err {
            ArchiveLayoutError::Link(ArchiveLinkError::UnresolvedExterns { names }) => {
                assert_eq!(names, vec!["_missing".to_string()]);
            }
            other => panic!("expected Link::UnresolvedExterns, got {other:?}"),
        }
    }

    /// Entry symbol must be a user function. Pointing it at a
    /// symbol that only exists in an archive surfaces a typed
    /// error.
    #[test]
    fn entry_must_be_user_func() {
        let foo = fn_leaf("_foo");
        let archive = build_short_name_archive(
            "a.o",
            &crate::symbol::write_test_object(std::slice::from_ref(&foo)),
        );
        let main = fn_with_extern_calls("_main", &["_foo"]);
        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main],
            entry: crate::symbol::test_symbol("_foo"), // wrong — _foo isn't a user fn
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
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
        };
        let err = compute_archive_layout(&cfg).unwrap_err();
        assert!(matches!(
            err,
            ArchiveLayoutError::EntryNotInUserFuncs { entry } if entry == "_foo"
        ));
    }
}
