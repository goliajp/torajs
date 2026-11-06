//! Per-member `__DATA,*` rebase-target collection — #9 SD-4c swap-2k
//! chunk 2b-1.
//!
//! Mirror of [`crate::user_class_layouts_layout::compute_class_layouts_rebase_targets`]
//! for staticlib member `__DATA,*` UNSIGNED relocs. Walks every
//! integrated member's `__DATA,*` sections, parses their reloc tables
//! (via [`crate::macho::read::member_data_apply::parse_member_section_relocs`]),
//! resolves each entry's target vaddr through the same sym-table +
//! `resolve_local_nsect` lookup the patcher uses, and returns one
//! `(slot_off_in_seg, target_off_in_image)` per UNSIGNED reloc.
//!
//! The output feeds `compute_chained_fixups_outputs` (chunk 2b-2) so
//! the `__DATA` segment's chain bucket includes a REBASE link for
//! every staticlib `__DATA,__const` vtable slot. Once wired, dyld
//! ASLR-slides every slot at image load, replacing the current
//! "write absolute vaddr → loader doesn't rebase → SIGSEGV under PIE"
//! failure observed in chunk 2a.
//!
//! Chunk 2b-1 ships the pure collector + unit tests with no caller —
//! 2b-2 extends `ChainedFixupsInputs`, 2b-3 widens
//! `build_chained_fixups`'s `__DATA` chain, 2b-4 swaps the patcher to
//! consume the encoder's link-value table.
//!
//! Strict-validation policy mirrors the patcher: any reloc kind
//! other than an 8-byte `UNSIGNED` (`0` on every CPU) surfaces
//! `UnknownRelocType` and an unresolved name `UnresolvedSymbol`. A
//! section-keyed slot (x86-64's pointers to `__cstring` / literals)
//! holds its target's member address, moved by that section's slide.

use torajs_macho::X86_64_RELOC_UNSIGNED as UNSIGNED;

use crate::archives_merge::MergedArchives;
use crate::format::{MachO, ObjectFormat};
use crate::layout_types::ArchiveLayout;
use crate::macho::read::member_apply::{MemberRelocApplyError, section_slide};
use crate::macho::read::member_obj::MemberObj;
use crate::macho::read::member_reloc::MemberRelocEntry;
use crate::macho::read::member_resolve::{MemberSymtab, resolve_local_nsect};
use crate::macho::read::member_sections::is_tlv_descriptor;
use crate::macho::write::chained_fixups_starts::RebaseTarget;
use crate::macho::write::data_section_layout::DataSectionLayout;
use crate::macho::write::non_text_layout::NonTextSectionLayout;
use crate::resolve::SymLookup;

/// Walk every integrated member's `__DATA,*` sections and produce one
/// `RebaseTarget` per UNSIGNED reloc. Skips zerofill sections
/// (`!has_file_storage` — no slot bytes exist to rebase) and skips
/// TLV descriptor sections (`is_tlv_descriptor(flags)` — those flow
/// through the per-thunk-slot chained-fixups bind path, not the
/// REBASE chain).
///
/// `data_seg_vmaddr` is the final `__DATA` segment vmaddr;
/// `slot_off_in_seg = section.final_vaddr + reloc.r_address -
/// data_seg_vmaddr` lets the chained-fixups encoder bucket each slot
/// into its 16 KB page. `target_off_in_image = target_vaddr -
/// MachO::IMAGE_BASE` matches the format-6 `target` field the REBASE
/// link encoder consumes.
///
/// Returns the targets in member-walk order — outer `member_layouts`
/// iteration order, inner `data_non_text_layouts[mi]` order, inner
/// reloc table order. 2b-3 / 2b-4 walk the result in the same order
/// so the patcher's index lines up with the encoder's link-value
/// output vec.
pub(crate) fn compute_member_data_rebase_targets(
    layout: &ArchiveLayout,
    merged: &MergedArchives<'_>,
    sym_table: &dyn SymLookup,
    data_seg_vmaddr: u64,
) -> Result<Vec<RebaseTarget>, MemberRelocApplyError> {
    let mut targets = Vec::new();
    for (mi, sections) in layout.data_non_text_layouts.iter().enumerate() {
        let member_layout = &layout.member_layouts[mi];
        let (archive_idx, member_idx) = member_layout.key;
        let obj = merged
            .obj(archive_idx, member_idx)
            .map_err(MemberRelocApplyError::Decode)?;
        collect_member_targets(
            &obj,
            sections,
            &member_layout.non_text_sections,
            sym_table,
            data_seg_vmaddr,
            member_layout.vaddr,
            &mut targets,
        )?;
    }
    // the GOT's slots after every member's, as the patcher writes them
    (layout.got).rebase_targets(sym_table, data_seg_vmaddr, &mut targets)?;
    Ok(targets)
}

/// Per-member collector — exposed at module scope so unit tests can
/// drive it with a hand-built `ArMember` + section layout pair
/// without having to materialize an `ArchiveLayout` / `MergedArchives`.
/// Pushes onto `targets` so the caller controls the output buffer
/// across the whole member walk.
///
/// `member_text_vaddr` is the final virtual address where the member's
/// `__TEXT,__text` payload lands — fed to [`resolve_local_nsect`] for
/// the `n_sect == 1` fallback (member-local sym in `__text`). The
/// previous swap-2k chunk 2b-1 wire incorrectly passed the per-section
/// `__DATA` vaddr here, so any vtable slot referencing a member-local
/// `__text` symbol (e.g. `<I64Writer as fmt::Write>::write_char`)
/// resolved to `data_seg_vmaddr + n_value`, producing the
/// `0x10011b920` (= `CORE_ALLOC + 4080`) SIGBUS observed under
/// `console.log(String(-1))` / `String(1000000)`.
fn collect_member_targets(
    obj: &MemberObj<'_>,
    data_sections: &[DataSectionLayout],
    non_text_sections: &[NonTextSectionLayout],
    sym_table: &dyn SymLookup,
    data_seg_vmaddr: u64,
    member_text_vaddr: u64,
    targets: &mut Vec<RebaseTarget>,
) -> Result<(), MemberRelocApplyError> {
    let mut symtab_cache = None;
    for s in data_sections {
        if !s.has_file_storage || is_tlv_descriptor(s.flags) {
            continue;
        }
        let relocs = obj.section_relocs(s.section_index)?;
        if relocs.is_empty() {
            continue;
        }
        let (symtab, by_sym) = match symtab_cache {
            Some((ref st, ref mut by_sym)) => (st, by_sym),
            None => {
                let st = obj.symtab()?;
                let by_sym = vec![None; st.nsyms as usize];
                let (st, by_sym) = symtab_cache.insert((st, by_sym));
                (&*st, by_sym)
            }
        };
        let mut payload = None;
        for r in &relocs {
            check_reloc(r, symtab)?;
            // a target is a function of the symbol index alone; a
            // vtable-heavy member names the same symbols many times
            let target_vaddr = if r.r_extern == 0 {
                let at = (obj, member_text_vaddr, (non_text_sections, data_sections));
                let payload = payload.get_or_insert_with(|| obj.payload(s.section_index));
                section_slot_target(r, at, payload)?
            } else {
                match by_sym[r.r_symbolnum as usize] {
                    Some(v) => v,
                    None => {
                        let v = resolve_target(
                            obj,
                            symtab,
                            r.r_symbolnum,
                            sym_table,
                            member_text_vaddr,
                            (non_text_sections, data_sections),
                        )?;
                        by_sym[r.r_symbolnum as usize] = Some(v);
                        v
                    }
                }
            };
            let slot_vaddr = s.final_vaddr + u64::from(r.r_address);
            debug_assert!(
                slot_vaddr >= data_seg_vmaddr,
                "data slot vaddr {slot_vaddr:#x} cannot precede __DATA segment base {data_seg_vmaddr:#x}",
            );
            debug_assert!(
                target_vaddr >= MachO::IMAGE_BASE,
                "data slot to symbol {} target vaddr {target_vaddr:#x} cannot precede the image base",
                r.r_symbolnum,
            );
            let slot_off_in_seg = slot_vaddr - data_seg_vmaddr;
            let target_off_in_image = target_vaddr - MachO::IMAGE_BASE;
            targets.push((slot_off_in_seg, target_off_in_image));
        }
    }
    Ok(())
}

/// A rebase slot must be an UNSIGNED pointer to a section of the
/// member or a named symbol of its own table.
fn check_reloc(r: &MemberRelocEntry, symtab: &MemberSymtab) -> Result<(), MemberRelocApplyError> {
    if r.r_type != UNSIGNED {
        return Err(MemberRelocApplyError::UnknownRelocType {
            r_type: r.r_type,
            r_address: r.r_address,
        });
    }
    if r.r_extern != 0 && r.r_symbolnum >= symtab.nsyms {
        return Err(MemberRelocApplyError::SymbolnumOutOfRange {
            r_symbolnum: r.r_symbolnum,
            nsyms: symtab.nsyms,
        });
    }
    Ok(())
}

type Sections<'s> = (&'s [NonTextSectionLayout], &'s [DataSectionLayout]);

/// The final address a section-keyed slot of `payload` points at: the
/// member address it holds, moved by its section's slide.
fn section_slot_target(
    r: &MemberRelocEntry,
    (obj, member_text_vaddr, (non_text, data)): (&MemberObj<'_>, u64, Sections<'_>),
    payload: &[u8],
) -> Result<u64, MemberRelocApplyError> {
    if r.r_length != 3 || r.r_pcrel != 0 {
        return Err(MemberRelocApplyError::UnknownRelocType {
            r_type: r.r_type,
            r_address: r.r_address,
        });
    }
    let slide = u8::try_from(r.r_symbolnum)
        .ok()
        .and_then(|o| section_slide(obj, member_text_vaddr, non_text, data, o))
        .ok_or(MemberRelocApplyError::InvalidSectionIndex {
            r_symbolnum: r.r_symbolnum,
            nsects: obj.sections().len(),
        })?;
    let at = r.r_address as usize;
    let stored = payload
        .get(at..at + 8)
        .ok_or(MemberRelocApplyError::PatchSiteOutOfRange {
            r_address: r.r_address,
            length_bytes: 8,
            text_size: payload.len(),
        })?;
    Ok(slide.wrapping_add(u64::from_le_bytes(stored.try_into().unwrap())))
}

/// The vaddr symbol `sym` of `member` resolves to: the sym table by
/// name, else the member-local section the row sits in.
fn resolve_target(
    obj: &MemberObj<'_>,
    symtab: &MemberSymtab,
    sym: u32,
    sym_table: &dyn SymLookup,
    member_text_vaddr: u64,
    (non_text_sections, data_sections): Sections<'_>,
) -> Result<u64, MemberRelocApplyError> {
    let name = obj.sym_name(symtab, sym)?;
    if let Some(v) = sym_table.vaddr(name) {
        return Ok(v);
    }
    resolve_local_nsect(
        obj.sym(symtab, sym),
        member_text_vaddr,
        non_text_sections,
        data_sections,
    )
    .ok_or_else(|| MemberRelocApplyError::UnresolvedSymbol {
        name: name.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macho::read::archive::{AR_HEADER_SIZE, AR_MAGIC, parse_archive};
    use crate::resolve::SymTable;
    use torajs_codegen::CompiledFunction;
    use torajs_codegen::frame::FrameLayout;
    use torajs_obj::write_object;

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

    fn fn_leaf(name: &str) -> CompiledFunction {
        CompiledFunction {
            name: name.into(),
            bytes: vec![0xC0, 0x03, 0x5F, 0xD6],
            relocs: Vec::new(),
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    fn data_section(
        section_index: u8,
        final_vaddr: u64,
        size: u32,
        flags: u32,
        has_file_storage: bool,
    ) -> DataSectionLayout {
        DataSectionLayout {
            section_index,
            sectname: [0; 16],
            segname: [0; 16],
            member_internal_offset: 0,
            size,
            flags,
            has_file_storage,
            final_file_offset: 0,
            final_vaddr,
            member_addr: 0,
            align: 0,
        }
    }

    /// A member that has no `__DATA,*` reloc table (single `__text`
    /// only) contributes zero targets — the collector short-circuits
    /// out of the file-storage section probe because the layout vec
    /// is empty.
    #[test]
    fn leaf_member_no_data_sections_yields_empty() {
        let foo = fn_leaf("_foo");
        let obj = write_object(std::slice::from_ref(&foo));
        let archive = build_short_name_archive("a.o", &obj);
        let members = parse_archive(&archive).unwrap();

        let mut targets = Vec::new();
        let sym_table = SymTable::new();
        collect_member_targets(
            &crate::macho::read::member_obj::MemberObj::parse(members[0]).unwrap(),
            &[],
            &[],
            &sym_table,
            0x2_0000_0000,
            0xDEAD_BEEF_DEAD_BEEFu64,
            &mut targets,
        )
        .expect("empty data sections short-circuits");
        assert!(targets.is_empty());
    }

    /// Zerofill sections (`!has_file_storage`) carry no slot bytes
    /// for dyld to rebase — the collector skips them even if the
    /// member happens to expose a stub layout entry.
    #[test]
    fn zerofill_section_is_skipped() {
        let foo = fn_leaf("_foo");
        let obj = write_object(std::slice::from_ref(&foo));
        let archive = build_short_name_archive("a.o", &obj);
        let members = parse_archive(&archive).unwrap();

        let zerofill = data_section(99, 0x2_0000_0000, 16, 0, /*has_file_storage*/ false);
        let mut targets = Vec::new();
        let sym_table = SymTable::new();
        collect_member_targets(
            &crate::macho::read::member_obj::MemberObj::parse(members[0]).unwrap(),
            &[zerofill],
            &[],
            &sym_table,
            0x2_0000_0000,
            0xDEAD_BEEF_DEAD_BEEFu64,
            &mut targets,
        )
        .expect("zerofill skip is a no-op");
        assert!(targets.is_empty());
    }

    /// `__DATA,__thread_vars` sections (`S_THREAD_LOCAL_VARIABLES`
    /// flag low 8 bits = 0x13) flow through the per-thunk-slot bind
    /// path, not the REBASE chain — the collector filters them
    /// before probing the reloc table.
    #[test]
    fn tlv_descriptor_section_is_skipped() {
        let foo = fn_leaf("_foo");
        let obj = write_object(std::slice::from_ref(&foo));
        let archive = build_short_name_archive("a.o", &obj);
        let members = parse_archive(&archive).unwrap();

        // S_THREAD_LOCAL_VARIABLES = 0x13 in the type field (low 8 bits).
        let tlv = data_section(99, 0x2_0000_0000, 24, 0x13, /*has_file_storage*/ true);
        let mut targets = Vec::new();
        let sym_table = SymTable::new();
        collect_member_targets(
            &crate::macho::read::member_obj::MemberObj::parse(members[0]).unwrap(),
            &[tlv],
            &[],
            &sym_table,
            0x2_0000_0000,
            0xDEAD_BEEF_DEAD_BEEFu64,
            &mut targets,
        )
        .expect("tlv descriptor skip is a no-op");
        assert!(targets.is_empty());
    }

    /// A section ordinal past the member's last LC_SEGMENT_64 section
    /// returns an empty reloc list from `parse_member_section_relocs`
    /// — the collector treats that as zero rebase contribution rather
    /// than surfacing an error (mirrors the patcher's empty short-
    /// circuit at `member_data_apply.rs::apply_member_data_const_relocs`).
    #[test]
    fn out_of_range_section_index_yields_empty_relocs() {
        let foo = fn_leaf("_foo");
        let obj = write_object(std::slice::from_ref(&foo));
        let archive = build_short_name_archive("a.o", &obj);
        let members = parse_archive(&archive).unwrap();

        // section_index past the leaf's only `__text` ordinal.
        let stub = data_section(99, 0x2_0000_0000, 16, 0, /*has_file_storage*/ true);
        let mut targets = Vec::new();
        let sym_table = SymTable::new();
        collect_member_targets(
            &crate::macho::read::member_obj::MemberObj::parse(members[0]).unwrap(),
            &[stub],
            &[],
            &sym_table,
            0x2_0000_0000,
            0xDEAD_BEEF_DEAD_BEEFu64,
            &mut targets,
        )
        .expect("out-of-range section index → empty reloc table → no targets");
        assert!(targets.is_empty());
    }

    /// `compute_member_data_rebase_targets` over an empty layout
    /// (no integrated members) returns an empty vec without touching
    /// the merged archives' per-member vectors — guards against
    /// pre-flight regressions when the worklist closure picks zero
    /// `__DATA,*`-carrying members.
    #[test]
    fn empty_layout_yields_empty() {
        use crate::archives_merge::MergedArchives;
        let image = torajs_rtimage::image::build(&[]).unwrap();
        let merged: MergedArchives<'_> =
            crate::archives_merge::merge_archive_indexes(&image).unwrap();
        let layout = empty_archive_layout();
        let sym_table = SymTable::new();
        let targets =
            compute_member_data_rebase_targets(&layout, &merged, &sym_table, 0x2_0000_0000)
                .expect("empty layout cannot fail");
        assert!(targets.is_empty());
    }

    /// Build a minimal `ArchiveLayout` with no integrated members so
    /// the empty-layout test path doesn't have to spell out every
    /// SD-4c-prereq+e8 field. Only the fields the collector reads
    /// (`member_layouts`, `data_non_text_layouts`) matter.
    fn empty_archive_layout() -> ArchiveLayout {
        ArchiveLayout {
            text_file_offset: 0,
            text_size: 0,
            text_vmaddr: 0,
            text_vmsize: 0,
            linkedit_file_offset: 0,
            linkedit_vmaddr: 0,
            linkedit_vmsize: 0,
            symoff: 0,
            stroff: 0,
            total_size: 0,
            nsyms: 0,
            strsize: 0,
            entry_file_offset: 0,
            fn_vaddrs: Vec::new(),
            member_layouts: Vec::new(),
            codesign_dataoff: 0,
            codesign_datasize: 0,
            dyld_imports: std::collections::BTreeMap::new(),
            has_dyld: false,
            stubs_section_vaddr: 0,
            stubs_section_size: 0,
            stubs_file_offset: 0,
            la_ptr_section_vaddr: 0,
            la_ptr_section_size: 0,
            la_ptr_file_offset: 0,
            data_vmsize: 0,
            data_filesize: 0,
            data_vmaddr: 0,
            stub_vaddrs: std::collections::BTreeMap::new(),
            chained_fixups_blob: Vec::new(),
            chained_fixups_dataoff: 0,
            chained_fixups_datasize: 0,
            la_ptr_slot_values: Vec::new(),
            non_text_region_file_offset: 0,
            non_text_region_size: 0,
            data_non_text_layouts: Vec::new(),
            data_non_text_file_offset: 0,
            data_non_text_file_size: 0,
            data_non_text_zerofill_vmsize: 0,
            data_merged_sections: Vec::new(),
            got: Default::default(),
            tlv_descriptors: Vec::new(),
            tlv_thunk_link_values: Vec::new(),
            user_strings_layout: crate::user_strings_layout::UserStringsLayout::default(),
            user_strings_payload: Vec::new(),
            user_data_globals_layout:
                crate::user_data_globals_layout::UserDataGlobalsLayout::default(),
            user_vtables_layout: crate::user_vtables_layout::UserVtablesLayout::default(),
            fn_name_table_layout: crate::fn_name_table_layout::FnNameTableLayout::default(),
            class_name_table_layout: crate::class_name_table_layout::ClassNameTableLayout::default(
            ),
            data_const_layout: crate::macho::write::data_const_layout::DataConstLayout::default(),
            text_rebase_link_values: Vec::new(),
            fn_name_rebase_target_count: 0,
            class_name_rebase_target_count: 0,
            baked_regex_rebase_target_count: 0,
        }
    }

    /// An x86-64 member's section-keyed `__DATA,__const` slot holds the
    /// member address of its target (4 bytes into `__cstring`): the
    /// rebase reaches that byte where `__cstring` landed.
    #[test]
    fn a_section_keyed_slot_rebases_to_its_moved_target() {
        use crate::macho::read::test_obj::{Sect, archive, info, member_obj, object};
        use torajs_macho::{CPU_TYPE_X86_64, X86_64_RELOC_UNSIGNED};
        let sect = |seg, name, addr, bytes: Vec<u8>, relocs| Sect {
            seg,
            name,
            addr,
            align: 0,
            flags: 0,
            bytes,
            relocs,
        };
        let slot = vec![(0, info(2, false, 3, false, X86_64_RELOC_UNSIGNED))];
        let sects = [
            sect("__TEXT", "__text", 0, vec![0xc3], Vec::new()),
            sect("__TEXT", "__cstring", 0x10, vec![0; 16], Vec::new()),
            sect(
                "__DATA",
                "__const",
                0x20,
                0x14u64.to_le_bytes().to_vec(),
                slot,
            ),
        ];
        let ar = archive(&object(CPU_TYPE_X86_64, &sects, &[]));
        let obj = member_obj(&ar);
        let (data_at, cstr_at) = (0x1_0000_c000u64, 0x1_0000_8000u64);
        let mut data = data_section(3, data_at, 8, 0, true);
        data.member_addr = 0x20;
        let cstr = NonTextSectionLayout {
            section_index: 2,
            sectname: [0; 16],
            segname: [0; 16],
            member_internal_offset: 0,
            size: 16,
            final_file_offset: 0,
            final_vaddr: cstr_at,
            member_addr: 0x10,
            align: 0,
        };
        let mut targets = Vec::new();
        let syms = SymTable::new();
        collect_member_targets(
            &obj,
            &[data],
            &[cstr],
            &syms,
            data_at,
            0x1_0000_4000,
            &mut targets,
        )
        .unwrap();
        assert_eq!(targets, [(0, cstr_at + 4 - MachO::IMAGE_BASE)]);
    }
}
