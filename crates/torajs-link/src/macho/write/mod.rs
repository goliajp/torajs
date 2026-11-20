//! Writing the Mach-O executable: header and load commands, the
//! segment and section layout, dyld stubs and lazy pointers, chained
//! fixups, TLV descriptors and the ad-hoc code signature.

pub mod archive_emit;
pub mod archive_emit_lc_meta;
pub(crate) mod archive_emit_lcs;
pub(crate) mod archive_emit_members;
#[cfg(test)]
mod archive_emit_overlay_tests;
pub mod archive_emit_retry;
#[cfg(test)]
mod archive_emit_unresolved_tests;
pub(crate) mod archive_layout_data;
pub(crate) mod archive_layout_linkedit;
pub(crate) mod archive_layout_text;
pub mod chained_fixups;
pub(crate) mod chained_fixups_call;
pub(crate) mod chained_fixups_starts;
pub mod data_const_layout;
pub mod data_section_emit;
pub mod data_section_layout;
#[cfg(test)]
mod data_section_layout_tlv_tests;
pub mod dyld_emit;
pub(crate) mod dyld_names;
pub mod dyld_syms;
pub(crate) mod dyld_syms_x86_64;
#[cfg(test)]
pub(crate) mod exec;
#[cfg(test)]
pub(crate) mod exec_baseline;
#[cfg(test)]
pub(crate) mod exec_layout;
pub mod got_layout;
pub mod lc;
pub mod non_text_layout;
pub mod sign;
pub mod stubs;
pub mod tlv_descriptor_layout;
pub mod tlv_sym_overrides;
pub mod tlv_template;
pub mod tlv_thunk_emit;
