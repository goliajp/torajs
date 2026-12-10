//! The names the link itself defines: the user functions, the tables
//! it bakes and the word holding the auxiliary vector's address, each
//! spelled as the config spells it, which for `Elf64` is the C name a
//! runtime member uses (`__torajs_class_layouts`).
//!
//! A member's reference lands only on what the program offers the
//! runtime: the tables, and the functions marked `exported`. Under a
//! format without a symbol prefix a program function can carry a
//! runtime definition's exact name (`__torajs_math_maxarr`), and a
//! member naming that definition must still reach the runtime's. The
//! same holds for the program's top-level bindings, laid out as data
//! globals under their source names: a binding named `pow` is not the
//! C library's `pow` a runtime member calls.

use std::collections::HashSet;

use crate::symbol::lt::CompiledFunction;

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

/// The names of the program's data globals, which only the program
/// itself reads.
pub fn data_global_names(cfg: &LinkConfig<Elf64>) -> impl Iterator<Item = Vec<u8>> + '_ {
    user_data_globals_extra_defined_syms(&cfg.data_globals)
        .into_iter()
        .map(|s| s.spelled().as_bytes().to_vec())
}

pub struct UserNames {
    /// Every definition of the program's: the functions with bytes,
    /// the tables and the data globals.
    own: HashSet<Vec<u8>>,
    /// The ones a member can reach: the exported functions and the
    /// tables, not the data globals.
    faces: HashSet<Vec<u8>>,
}

impl UserNames {
    /// The names of `cfg` with `funcs` for its functions: the list an
    /// elide probe assumed, or the config's own.
    pub fn collect(cfg: &LinkConfig<Elf64>, funcs: &[CompiledFunction]) -> UserNames {
        let tables: HashSet<Vec<u8>> = user_strings_extra_defined_syms(&cfg.strings)
            .into_iter()
            .chain(user_vtables_extra_defined_syms(&cfg.vtable_globals))
            .chain(user_class_layouts_extra_defined_syms::<Elf64>(
                &cfg.class_layouts,
                cfg.force_emit_class_layouts_globals,
            ))
            .chain(fn_name_table_extra_defined_syms::<Elf64>(
                &cfg.fn_name_globals,
                cfg.force_emit_fn_name_globals,
            ))
            .chain(class_name_table_extra_defined_syms::<Elf64>(
                &cfg.class_names,
                cfg.force_emit_class_names_globals,
            ))
            .chain(user_regex_baked_extra_defined_syms(
                &cfg.baked_regex_entries,
            ))
            .chain(cfg.sym_table.keys().cloned())
            .chain([crate::symbol::linker_own_symbol(
                crate::symbol::LinkerOwn::ElfAuxv,
            )])
            .map(|s| s.spelled().as_bytes().to_vec())
            .collect();
        let defined = funcs.iter().filter(|f| !f.bytes.is_empty());
        let mut own = tables.clone();
        own.extend(
            defined
                .clone()
                .map(|f| f.name.spelled().as_bytes().to_vec()),
        );
        own.extend(data_global_names(cfg));
        let mut faces = tables;
        faces.extend(
            defined
                .filter(|f| f.exported)
                .map(|f| f.name.spelled().as_bytes().to_vec()),
        );
        UserNames { own, faces }
    }

    /// Whether a member's reference to `name` lands on a definition of
    /// the link's own.
    pub fn for_member(&self, name: &[u8]) -> bool {
        self.faces.contains(name)
    }

    /// Whether a user function's reference to `name` lands on a
    /// definition of the link's own (a fn address alias is one).
    pub fn for_user(&self, name: &str) -> bool {
        self.own.contains(name.as_bytes()) || parse_fn_addr_alias(name).is_some()
    }
}

#[cfg(test)]
mod tests {
    use crate::symbol::lt::CompiledFunction;
    use torajs_codegen::frame::FrameLayout;

    use super::UserNames;
    use crate::format::{Elf64, ElfMachine};
    use crate::link_config::{LinkConfig, UserDataGlobalEntry};
    use crate::resolve::SymTable;

    fn f(name: &str, exported: bool) -> CompiledFunction {
        CompiledFunction {
            name: crate::symbol::test_function(name),
            bytes: vec![0; 4],
            relocs: Vec::new(),
            frame: FrameLayout::leaf_no_spill(),
            exported,
        }
    }

    #[test]
    fn a_member_reaches_only_what_the_program_exports() {
        let cfg = LinkConfig {
            format: Elf64 {
                machine: ElfMachine::Aarch64,
            },
            user_loops: Default::default(),
            funcs: vec![
                f("_main", false),
                f("__torajs_math_maxarr", false),
                f("__torajs_obj_alloc", true),
            ],
            entry: crate::symbol::test_symbol("_main"),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[]).unwrap().into(),
            strings: Vec::new(),
            data_globals: vec![UserDataGlobalEntry {
                sym: crate::symbol::test_function("pow"),
                size: 8,
                align_log2: 3,
            }],
            vtable_globals: Vec::new(),
            class_layouts: Vec::new(),
            force_emit_class_layouts_globals: true,
            fn_name_globals: Vec::new(),
            force_emit_fn_name_globals: false,
            class_names: Vec::new(),
            force_emit_class_names_globals: false,
            baked_regex_entries: Vec::new(),
        };
        let names = UserNames::collect(&cfg, &cfg.funcs);
        assert!(!names.for_member(b"__torajs_math_maxarr"));
        assert!(names.for_user("__torajs_math_maxarr"));
        assert!(names.for_member(b"__torajs_obj_alloc"));
        assert!(names.for_member(b"__torajs_class_layouts"));
        // a top-level binding named like a C function is the program's
        assert!(!names.for_member(b"pow"));
        assert!(names.for_user("pow"));
    }
}
