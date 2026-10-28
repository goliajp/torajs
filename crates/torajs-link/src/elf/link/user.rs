//! The names the link itself defines: the user functions and the
//! tables it bakes. A runtime member refers to those under the ELF
//! spelling (`__torajs_class_layouts`) while the config spells some of
//! them the Mach-O way, with one more underscore
//! (`___torajs_class_layouts`, `___torajs_obj_alloc`); the lookups
//! here accept both so the link reads one config for both formats.

use std::collections::HashSet;

use crate::class_name_table_layout::class_name_table_extra_defined_syms;
use crate::fn_addr_syms::parse_fn_addr_alias;
use crate::fn_name_table_layout::fn_name_table_extra_defined_syms;
use crate::format::Elf64;
use crate::link_config::LinkConfig;
use crate::user_class_layouts_layout::user_class_layouts_extra_defined_syms;
use crate::user_data_globals_layout::user_data_globals_extra_defined_syms;
use crate::user_regex_baked_layout::user_regex_baked_extra_defined_syms;
use crate::user_strings_layout::user_strings_extra_defined_syms;
use crate::user_vtables_layout::user_vtables_extra_defined_syms;

pub struct UserNames {
    names: HashSet<Vec<u8>>,
}

impl UserNames {
    pub fn collect(cfg: &LinkConfig<Elf64>) -> UserNames {
        let mut names: HashSet<Vec<u8>> = cfg
            .funcs
            .iter()
            .filter(|f| !f.bytes.is_empty())
            .map(|f| f.name.clone().into_bytes())
            .collect();
        let tables = user_strings_extra_defined_syms(&cfg.strings)
            .into_iter()
            .chain(user_vtables_extra_defined_syms(&cfg.vtable_globals))
            .chain(user_data_globals_extra_defined_syms(&cfg.data_globals))
            .chain(user_class_layouts_extra_defined_syms(
                &cfg.class_layouts,
                cfg.force_emit_class_layouts_globals,
            ))
            .chain(fn_name_table_extra_defined_syms(
                &cfg.fn_name_globals,
                cfg.force_emit_fn_name_globals,
            ))
            .chain(class_name_table_extra_defined_syms(
                &cfg.class_names,
                cfg.force_emit_class_names_globals,
            ))
            .chain(user_regex_baked_extra_defined_syms(
                &cfg.baked_regex_entries,
            ))
            .chain(cfg.sym_table.keys().cloned());
        names.extend(tables.map(String::into_bytes));
        UserNames { names }
    }

    fn has(&self, name: &[u8]) -> bool {
        self.names.contains(name)
    }

    /// Whether a member's reference to `name` lands on a definition of
    /// the link's own.
    pub fn for_member(&self, name: &[u8]) -> bool {
        self.has(name) || self.has(&macho_spelling(name))
    }

    /// Whether a user function's reference to `name` lands on a
    /// definition of the link's own (a fn address alias is one).
    pub fn for_user(&self, name: &str) -> bool {
        self.has(name.as_bytes()) || parse_fn_addr_alias(name).is_some()
    }
}

/// `name` with the Mach-O underscore in front.
pub fn macho_spelling(name: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(name.len() + 1);
    v.push(b'_');
    v.extend_from_slice(name);
    v
}

/// `name` without the Mach-O underscore, when it has one.
pub fn elf_spelling(name: &[u8]) -> Option<&[u8]> {
    name.strip_prefix(b"_")
}
