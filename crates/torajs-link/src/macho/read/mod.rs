//! Reading the Mach-O member objects rustc writes into the runtime
//! archives: load commands, sections, nlist rows and reloc tables, the
//! reloc application over member payloads, and the section / table
//! rewrite a dead-strip cut reads through.

pub mod archive;
pub(crate) mod dead_strip_rewrite_relocs;
pub(crate) mod dead_strip_rewrite_sections;
pub(crate) mod dead_strip_rewrite_tables;
pub mod member_apply;
mod member_apply_error;
pub(crate) mod member_apply_patch;
pub(crate) mod member_apply_x86_64;
pub mod member_data_apply;
pub mod member_obj;
#[cfg(test)]
mod member_obj_check;
mod member_obj_syms;
pub mod member_reloc;
pub mod member_resolve;
pub(crate) mod member_section_apply;
pub mod member_sections;
pub mod member_symtab;
pub mod member_symtab_list;
pub mod member_text;
#[cfg(test)]
pub(crate) mod test_obj;
