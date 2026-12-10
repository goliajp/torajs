//! SD-4c-prereq+e8 — `__DATA_CONST` segment layout for the rodata
//! tables that hold ABSOLUTE pointers and so need dyld to stamp the
//! ASLR slide at load: class_layouts / fn_name_table /
//! class_name_table / baked regex. Apple's kernel codesigns `__TEXT`
//! pages — once dyld walks the chained-fixup chain and rewrites a
//! slot, the page hash diverges from what `LC_CODE_SIGNATURE`
//! recorded and the kernel terminates the process with `SIGKILL
//! (Code Signature Invalid)`. Every modern arm64 macOS binary
//! (swift / objc / rustc) moves such slots into a dedicated
//! `__DATA_CONST` segment instead: dyld can fix it up at load time,
//! and the `SG_READ_ONLY` segment flag tells the kernel to apply
//! `mprotect(PROT_READ)` after the fixup walk so the data is still
//! effectively immutable.
//!
//! `__vtable_<C>` slots lived here from e8 to r505. r506 made them
//! RELATIVE (`target - table_base`, see `user_vtables_layout`), which
//! needs no fixup — they are back in `__TEXT` rodata, and a program
//! whose only pointer table was its vtables no longer carries this
//! segment (one 16 KB page, the whole cost of a class override).
//!
//! Wire format references:
//! - `<mach-o/loader.h>` — `segment_command_64.flags` carries
//!   `SG_READ_ONLY = 0x10`
//! - Apple dyld source `dyld3/Loader.cpp` walks segments with
//!   `SG_READ_ONLY` and applies the post-fixup mprotect

use crate::archive_link::ArchiveLayout;
use crate::format::{MachO, ObjectFormat};
use crate::link_config::LinkConfig;
use crate::program_tables::{PointerTables, lay_pointer_tables};
use crate::user_vtables_layout::build_user_vtables_payload;
use torajs_macho::{VM_PROT_READ, VM_PROT_WRITE};
use torajs_obj::SegmentCommand64;

/// `segment_command_64.flags` — segment becomes read-only after dyld
/// finishes applying chained fixups. The kernel codesign verifier
/// rehashes the page after dyld's mprotect, so the hash recorded in
/// `LC_CODE_SIGNATURE` matches the immutable post-fixup state and
/// runtime verification stays green.
pub const SG_READ_ONLY: u32 = 0x10;

/// Result of laying out the `__DATA_CONST` segment. When
/// `has_data_const` is false the caller skips emitting the
/// `LC_SEGMENT_64 __DATA_CONST` load command and downstream
/// segment indices stay unchanged from the pre-e8 layout.
#[derive(Debug, Clone, Default)]
pub struct DataConstLayout {
    /// class_layouts, the fn-name table, the class-name table and the
    /// baked regexes, from the segment base; every table empty (and
    /// the default layouts) when `has_data_const` is false.
    pub tables: PointerTables,
    /// File offset of the `__DATA_CONST` segment's first byte.
    /// Equals `text_segment_file_offset + text_vmsize` in our layout.
    pub segment_file_offset: u32,
    /// Image-relative vmaddr of the segment's first byte. Equals
    /// `text_vmaddr + text_vmsize`.
    pub segment_vmaddr: u64,
    /// Page-aligned size of the segment's file payload. Equals
    /// `segment_vmsize` because every table here is file-backed (no
    /// zerofill).
    pub segment_filesize: u64,
    /// Page-aligned virtual size of the segment. dyld's chained-fixup
    /// `page_start[]` table walks every page in this range.
    pub segment_vmsize: u64,
    /// `false` when no table is present — the caller short-circuits
    /// every `__DATA_CONST` emit hook and the segment is not emitted.
    pub has_data_const: bool,
}

/// Does this config put anything into `__DATA_CONST`? The one
/// predicate both the load-command sizing (`archive_layout_text`) and
/// this layout consult — r499: the sizing used to test a shorter list
/// (no class-name table, no baked-regex region) and the mismatch was
/// invisible only while `tr build` forced every table on; the first
/// derived-off flag exposed it as a one-LC overrun on regex programs.
pub fn data_const_present<F>(cfg: &LinkConfig<F>) -> bool {
    !cfg.class_layouts.is_empty()
        || cfg.force_emit_class_layouts_globals
        || !cfg.fn_name_globals.is_empty()
        || cfg.force_emit_fn_name_globals
        || !cfg.class_names.is_empty()
        || cfg.force_emit_class_names_globals
        || !cfg.baked_regex_entries.is_empty()
}

/// Compute the `__DATA_CONST` segment layout. `segment_file_offset_base`
/// and `segment_vmaddr_base` are the file / virtual addresses of the
/// segment's first byte — `text_segment_file_offset + text_vmsize` and
/// `text_vmaddr + text_vmsize`. With every table empty the returned
/// layout has `has_data_const = false` and `segment_vmsize = 0`;
/// callers skip every `__DATA_CONST` emit path in that case.
pub fn compute_data_const_layout<F>(
    cfg: &LinkConfig<F>,
    segment_file_offset_base: u32,
    segment_vmaddr_base: u64,
) -> DataConstLayout {
    if !data_const_present(cfg) {
        return DataConstLayout {
            tables: PointerTables::default(),
            segment_file_offset: segment_file_offset_base,
            segment_vmaddr: segment_vmaddr_base,
            segment_filesize: 0,
            segment_vmsize: 0,
            has_data_const: false,
        };
    }
    let tables = lay_pointer_tables(cfg, segment_file_offset_base, segment_vmaddr_base);
    // Page-align so dyld's chained-fixup page walker can index from
    // the segment base — `page_start[]` always covers whole pages.
    let segment_vmsize = u64::from(tables.total).div_ceil(MachO::PAGE) * MachO::PAGE;
    DataConstLayout {
        tables,
        segment_file_offset: segment_file_offset_base,
        segment_vmaddr: segment_vmaddr_base,
        segment_filesize: segment_vmsize,
        segment_vmsize,
        has_data_const: true,
    }
}

/// Build the `__DATA_CONST` `LC_SEGMENT_64` load command for the
/// emit pass. Returns `None` when `has_data_const` is false so the
/// caller can `let Some(s) = build_data_const_segment(layout) else { skip }`.
/// `maxprot/initprot = RW` lets dyld apply chained-fixup rebases;
/// `flags = SG_READ_ONLY` tells the kernel to `mprotect(PROT_READ)`
/// once dyld is done so codesigned page hashes stay valid.
pub fn build_data_const_segment(layout: &DataConstLayout) -> Option<SegmentCommand64> {
    if !layout.has_data_const {
        return None;
    }
    Some(SegmentCommand64 {
        segname: "__DATA_CONST".into(),
        vmaddr: layout.segment_vmaddr,
        vmsize: layout.segment_vmsize,
        fileoff: u64::from(layout.segment_file_offset),
        filesize: layout.segment_filesize,
        maxprot: VM_PROT_READ | VM_PROT_WRITE,
        initprot: VM_PROT_READ | VM_PROT_WRITE,
        flags: SG_READ_ONLY,
        sections: Vec::new(),
    })
}

/// Write the `__DATA_CONST` segment payload, the pointer tables'
/// bytes in table order. Pads the buf cursor up to
/// `segment_file_offset` first so the region lands where the layout
/// said.
pub fn write_data_const_payload(
    buf: &mut Vec<u8>,
    layout: &DataConstLayout,
    payloads: &[Vec<u8>; 4],
) {
    if !layout.has_data_const {
        return;
    }
    let off = layout.segment_file_offset as usize;
    if buf.len() < off {
        buf.resize(off, 0);
    }
    for p in payloads {
        buf.extend_from_slice(p);
    }
}

/// The relative vtable payload and the four `__DATA_CONST` table
/// payloads of `layout`, the pointer tables' slots filled with their
/// chain link values. Inlined into the link with the two helpers kept
/// out of line, so the link compiles to the same calls as when this
/// assembly sat in its body.
#[inline(always)]
pub(crate) fn table_payloads(
    cfg: &LinkConfig<MachO>,
    layout: &ArchiveLayout,
) -> (Vec<u8>, [Vec<u8>; 4]) {
    // relative vtable slots resolve straight off the fn vaddr
    // table; no chain link value is involved.
    let user_vtables_payload =
        build_user_vtables_payload(&layout.user_vtables_layout, &layout.fn_vaddrs);
    let data_const_payloads = layout
        .data_const_layout
        .tables
        .payloads(&cfg.baked_regex_entries, text_rebase_regions(layout));
    (user_vtables_payload, data_const_payloads)
}

/// `text_rebase_link_values` split into class_layouts | fn_name_table
/// | class_name_table | baked_regex. The class_layouts count is the
/// head computed by subtraction, so the split has one source of truth.
#[inline(never)]
fn text_rebase_regions(layout: &ArchiveLayout) -> [&[u64]; 4] {
    let total_text_rebase = layout.text_rebase_link_values.len();
    let fn_name_count = layout.fn_name_rebase_target_count;
    let class_name_count = layout.class_name_rebase_target_count;
    let baked_regex_count = layout.baked_regex_rebase_target_count;
    let class_count = total_text_rebase
        .checked_sub(fn_name_count + class_name_count + baked_regex_count)
        .expect("text_rebase_link_values has fewer entries than the 3 fixed regions combined");
    let (class_lv, rest) = layout.text_rebase_link_values.split_at(class_count);
    let (fn_name_lv, rest) = rest.split_at(fn_name_count);
    let (class_name_lv, baked_regex_lv) = rest.split_at(class_name_count);
    debug_assert_eq!(baked_regex_lv.len(), baked_regex_count);
    [class_lv, fn_name_lv, class_name_lv, baked_regex_lv]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link_config::UserFnNameEntry;

    fn fn_name_entry(fid: u32, sid: u32, name_len: u32) -> UserFnNameEntry {
        UserFnNameEntry {
            func_id: torajs_codegen::FuncId(fid),
            name_ptr_sym: crate::symbol::test_symbol(&format!("__user_string_{sid}")),
            name_len,
            arity: 0,
            src_ptr_sym: None,
            src_len: 0,
        }
    }

    fn empty_cfg() -> LinkConfig<MachO> {
        LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: Vec::new(),
            entry: crate::symbol::test_symbol("_main"),
            sym_table: crate::resolve::SymTable::new(),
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

    fn layout_with_fn_names(
        fn_names: &[UserFnNameEntry],
        file_offset_base: u32,
        vmaddr_base: u64,
    ) -> DataConstLayout {
        let cfg = LinkConfig {
            fn_name_globals: fn_names.to_vec(),
            ..empty_cfg()
        };
        compute_data_const_layout(&cfg, file_offset_base, vmaddr_base)
    }

    #[test]
    fn empty_input_marks_segment_absent() {
        let layout = layout_with_fn_names(&[], 0x4000, 0x1_0000_4000);
        assert!(!layout.has_data_const);
        assert_eq!(layout.segment_vmsize, 0);
        assert_eq!(layout.segment_filesize, 0);
        assert!(layout.tables.fn_names.entries.is_empty());
    }

    #[test]
    fn fn_name_globals_alone_emits_one_page() {
        // Only fn_name_globals — the segment must still emit so the
        // runtime helper's externs resolve to a defined region, and
        // the table lands at the segment base.
        let fn_names = [fn_name_entry(0, 0, 3), fn_name_entry(1, 1, 5)];
        let layout = layout_with_fn_names(&fn_names, 0x4000, 0x1_0000_4000);
        assert!(layout.has_data_const);
        assert_eq!(layout.tables.fn_names.entries.len(), 2);
        // 2 × 40 entries + 8 count = 88; page-aligned to 0x4000.
        assert_eq!(layout.tables.fn_names.total_size, 88);
        assert_eq!(layout.segment_vmsize, 0x4000);
        assert_eq!(layout.segment_filesize, 0x4000);
        assert_eq!(layout.tables.fn_names.table_vaddr, 0x1_0000_4000);
    }

    #[test]
    fn segment_base_offsets_propagate_to_layout() {
        // file_offset_base / vmaddr_base mismatch — checks the helper
        // doesn't re-derive them from anywhere else.
        let fn_names = [fn_name_entry(0, 0, 3)];
        let layout = layout_with_fn_names(&fn_names, 0x8000, 0x1_0000_8000);
        assert_eq!(layout.segment_file_offset, 0x8000);
        assert_eq!(layout.segment_vmaddr, 0x1_0000_8000);
        assert_eq!(layout.tables.fn_names.table_vaddr, 0x1_0000_8000);
    }

    /// r499 — the sizing predicate and the layout's own emptiness
    /// test must agree on every table, or the load-command region
    /// overruns `text_file_offset` by one segment command. r506: a
    /// vtable-only config no longer puts anything here.
    #[test]
    fn presence_predicate_matches_layout_for_every_table() {
        let base = empty_cfg();
        let layout_of = |c: &LinkConfig<MachO>| {
            compute_data_const_layout(c, 0x4000, 0x1_0000_4000).has_data_const
        };
        assert!(!data_const_present(&base));
        assert_eq!(layout_of(&base), data_const_present(&base));
        let mut only_vtables = base.clone();
        only_vtables
            .vtable_globals
            .push(crate::link_config::UserVtableEntry {
                sym: crate::symbol::test_function("__vtable_A"),
                slot_fids: vec![Some(torajs_codegen::FuncId(0))],
            });
        assert!(!data_const_present(&only_vtables));
        assert_eq!(layout_of(&only_vtables), data_const_present(&only_vtables));
        let mut only_class_names = base.clone();
        only_class_names.force_emit_class_names_globals = true;
        assert!(data_const_present(&only_class_names));
        assert_eq!(
            layout_of(&only_class_names),
            data_const_present(&only_class_names)
        );
        let mut only_fn_names = base.clone();
        only_fn_names.force_emit_fn_name_globals = true;
        assert_eq!(
            layout_of(&only_fn_names),
            data_const_present(&only_fn_names)
        );
    }

    #[test]
    fn sg_read_only_flag_matches_apple_loader_h() {
        // Locked-in constant — Apple's mach-o/loader.h defines
        // `SG_READ_ONLY = 0x10` and dyld branches on it to apply the
        // post-fixup mprotect.
        assert_eq!(SG_READ_ONLY, 0x10);
    }
}
