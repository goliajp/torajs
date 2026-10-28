//! The names the link itself defines: the user functions and the
//! tables it bakes. A runtime member refers to those under the ELF
//! spelling (`__torajs_class_layouts`) while the config spells some of
//! them the Mach-O way, with one more underscore
//! (`___torajs_class_layouts`); the lookups here accept both so the
//! link reads one config for both formats.
//!
//! A member's reference lands only on what the program offers the
//! runtime: the tables, and the functions marked `exported`. Under a
//! format without a symbol prefix a program function can carry a
//! runtime definition's exact name (`__torajs_math_maxarr`), and a
//! member naming that definition must still reach the runtime's.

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
    /// Every definition of the program's: the functions with bytes
    /// and the tables.
    own: HashSet<Vec<u8>>,
    /// The ones a member can reach: the exported functions and the
    /// tables.
    faces: HashSet<Vec<u8>>,
}

impl UserNames {
    pub fn collect(cfg: &LinkConfig<Elf64>) -> UserNames {
        let tables: HashSet<Vec<u8>> = user_strings_extra_defined_syms(&cfg.strings)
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
            .chain(cfg.sym_table.keys().cloned())
            .map(String::into_bytes)
            .collect();
        let defined = cfg.funcs.iter().filter(|f| !f.bytes.is_empty());
        let mut own = tables.clone();
        own.extend(defined.clone().map(|f| f.name.clone().into_bytes()));
        let mut faces = tables;
        faces.extend(
            defined
                .filter(|f| f.exported)
                .map(|f| f.name.clone().into_bytes()),
        );
        UserNames { own, faces }
    }

    /// Whether a member's reference to `name` lands on a definition of
    /// the link's own.
    pub fn for_member(&self, name: &[u8]) -> bool {
        self.faces.contains(name) || self.faces.contains(&macho_spelling(name))
    }

    /// Whether a user function's reference to `name` lands on a
    /// definition of the link's own (a fn address alias is one).
    pub fn for_user(&self, name: &str) -> bool {
        self.own.contains(name.as_bytes()) || parse_fn_addr_alias(name).is_some()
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

#[cfg(test)]
mod tests {
    use torajs_codegen::CompiledFunction;
    use torajs_codegen::frame::FrameLayout;

    use super::UserNames;
    use crate::format::Elf64;
    use crate::link_config::LinkConfig;
    use crate::resolve::SymTable;

    fn f(name: &str, exported: bool) -> CompiledFunction {
        CompiledFunction {
            name: name.into(),
            bytes: vec![0; 4],
            relocs: Vec::new(),
            frame: FrameLayout::leaf_no_spill(),
            exported,
        }
    }

    #[test]
    fn a_member_reaches_only_what_the_program_exports() {
        let cfg = LinkConfig {
            format: Elf64,
            user_loops: Default::default(),
            funcs: vec![
                f("_main", false),
                f("__torajs_math_maxarr", false),
                f("__torajs_obj_alloc", true),
            ],
            entry: "_main".into(),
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
            force_emit_class_layouts_globals: true,
            fn_name_globals: Vec::new(),
            force_emit_fn_name_globals: false,
            class_names: Vec::new(),
            force_emit_class_names_globals: false,
            baked_regex_entries: Vec::new(),
        };
        let names = UserNames::collect(&cfg);
        assert!(!names.for_member(b"__torajs_math_maxarr"));
        assert!(names.for_user("__torajs_math_maxarr"));
        assert!(names.for_member(b"__torajs_obj_alloc"));
        assert!(names.for_member(b"__torajs_class_layouts"));
    }
}
