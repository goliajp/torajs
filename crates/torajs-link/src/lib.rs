//! In-house linker for the torajs AOT pipeline.
//!
//! `torajs_link` is the bridge from `crate::symbol::lt::CompiledFunction`s
//! (for Mach-O already wrapped into `.o`s by `torajs_obj`) and the
//! runtime staticlibs to a final executable: a Mach-O `MH_EXECUTE`
//! that macOS dyld can load and run, or a static ELF for Linux
//! (`elf/`). No `object` / `goblin` / system `ld64` dep — every byte
//! the linker writes goes through hand-rolled bit-pack helpers, lined
//! up field-for-field with the ARMv8-A ARM, Apple's
//! `mach-o/loader.h` and the ELF gABI.
//!
//! What it covers:
//!
//! - ARM64 (and x86-64) reloc instruction patchers: given an
//!   instruction word and a resolved displacement / page-offset /
//!   target address, return the patched word, verified against the
//!   ARMv8-A ARM C7.2.x encoding tables with hand-encoded round
//!   trips.
//! - multi-function sym resolve + in-place reloc patching
//!   (BL / ADRP+ADD / AbsPtr64).
//! - `MH_EXECUTE` layout: `__PAGEZERO` + `__TEXT` (RX) +
//!   `__LINKEDIT` (R), virtual-address assignment from
//!   `0x100000000` upward.
//! - `LC_MAIN` + `LC_BUILD_VERSION` + `LC_LOAD_DYLINKER` +
//!   `LC_LOAD_DYLIB libSystem` + `LC_SYMTAB` + `LC_DYSYMTAB` +
//!   `LC_DYLD_CHAINED_FIXUPS` (or `LC_DYLD_INFO_ONLY` fallback).
//! - ad-hoc `LC_CODE_SIGNATURE` (`codesign -s -` in Rust); macOS 14+
//!   refuses to load unsigned binaries.
//! - `.a` archive parse (static-library symbol resolution for
//!   `libtorajs_*.a`), dead-strip, and the prelinked runtime image
//!   `tr run` maps.
//!
//! The crate is `#![deny(unsafe_code)]` — linking is pure byte /
//! integer arithmetic, no FFI or raw-pointer work. The one exception
//! is the codesigner's SHA-256 block function, which calls the ARMv8
//! SHA instructions through `core::arch`. ARM64 is little-
//! endian, matching the Mach-O on-disk byte order, so every emitted
//! 32-bit instruction word lands LE without an explicit byte-order
//! shim.

#![deny(unsafe_code)]

pub mod archive_link;
pub mod archive_link_extra_syms;
pub mod archive_link_member_scan;
pub mod archive_link_rebase_assembly;
pub mod archives_merge;
pub mod archives_merge_overlay;
pub mod class_name_table_layout;
pub mod coff;
mod dead_strip_config;
mod dead_strip_cut;
mod dead_strip_diag;
mod dead_strip_dom;
mod dead_strip_dom_tree;
mod dead_strip_elide;
mod dead_strip_elide_columns;
mod dead_strip_elide_guard;
mod dead_strip_elide_judge;
mod dead_strip_elide_patch;
mod dead_strip_elide_work;
mod dead_strip_live_dump;
mod dead_strip_reach;
mod dead_strip_reach_build;
mod dead_strip_reach_cache;
mod dead_strip_reach_edges;
mod dead_strip_reach_encode;
mod dead_strip_reach_encode_edges;
mod dead_strip_reach_relocs;
mod dead_strip_reach_resolve;
mod dead_strip_reach_seen;
mod dead_strip_reach_table;
mod dead_strip_reach_table_edges;
mod dead_strip_reach_walk;
mod dead_strip_repack;
mod dead_strip_rewrite;
mod dead_strip_who;
pub(crate) mod defined_extern_resolve;
pub mod elf;
pub mod exec_user_entries;
pub mod fn_addr_syms;
pub mod fn_name_table_layout;
pub(crate) mod force_emit_derive;
pub mod format;
pub mod isa_arm64;
mod isa_ops;
pub mod isa_relocs;
pub mod isa_x86_64;
pub mod layout_types;
pub mod link_config;
mod link_defs;
mod link_map;
pub mod macho;
pub(crate) mod member_data_rebase_layout;
pub mod member_record;
pub mod os_darwin;
pub mod phase_timer;
pub mod program_tables;
pub mod resolve;
pub mod rtlinked_build;
mod rtlinked_build_encode;
mod rtlinked_build_regions;
mod rtlinked_build_tlv;
mod rtlinked_build_wrap;
pub mod rtlinked_format;
mod rtlinked_format_check;
pub mod rtlinked_program;
pub mod runtime_optional_check;
pub mod runtime_prestrip;
mod runtime_prestrip_pack;
mod sym_rows;
pub mod symbol;
pub mod text_payload;
pub mod user_class_layouts_layout;
pub mod user_data_globals_layout;
pub mod user_dead_strip;
pub mod user_regex_baked_layout;
pub mod user_strings_emit;
pub mod user_strings_layout;
pub mod user_vtables_layout;

pub use archive_link::{ArchiveLayout, ArchiveLayoutError, MemberLayout, compute_archive_layout};
pub use archives_merge::{
    ArchiveLinkError, ArchiveMergeError, MergedArchives, MergedSymbol, RequiredMembers,
    compute_required_members, merge_archive_indexes, parse_member_undef_externs,
};
pub use isa_arm64::STUB_SIZE;
pub use isa_arm64::{patch_branch26, patch_page21, patch_pageoff12, write_unsigned64};
pub use link_config::LinkConfig;
pub use macho::read::member_apply::{
    MemberRelocApplyError, PatchKind, apply_member_relocs, classify_section_reloc,
};
pub use macho::read::member_reloc::{MemberRelocEntry, MemberRelocError, parse_member_text_relocs};
pub use macho::read::member_sections::{MemberSectionInfo, collect_member_sections};
pub use macho::read::member_text::{MemberTextError, parse_member_text_section};
pub use macho::write::archive_emit::{link_to_exec_for_exit, link_to_exec_with_archives};
pub use macho::write::archive_emit_retry::{link_to_exec_for_exit_over, overlay_defining};
pub use macho::write::dyld_syms::{is_libsystem_resolved, libsystem_sym_count};
pub use macho::write::non_text_layout::{
    NonTextLayoutError, NonTextLayoutResult, NonTextSectionLayout, compute_non_text_layouts,
};
pub use macho::write::stubs::LA_PTR_SLOT_SIZE;
pub use resolve::{ResolvedFunction, SymTable};
