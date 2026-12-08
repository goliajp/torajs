//! A function's id by its name, the first function so named.
//!
//! Passes look the runtime's functions up by name, a few times each and
//! some hundred times over the pipeline, in a module whose declarations
//! alone number in the hundreds. While [`transform_module`] runs, the
//! names are hashed once into a table kept on this thread and extended
//! as functions are added; outside it (a pass run on its own) a lookup
//! walks the list.
//!
//! The table holds for as long as the pipeline only appends functions:
//! no pass removes, reorders or renames one, or puts a function of
//! another name in an existing slot; [`appending`] tells a reader it
//! may count on that. A found entry is still checked against the name
//! asked for, so two names sharing a hash read the list instead.
//!
//! [`transform_module`]: crate::transform_module

use std::cell::RefCell;
use std::hash::{BuildHasher, BuildHasherDefault};

use crate::id_hash::{HashMap, IdHasher};

use torajs_core::ssa::{FuncId, Kernel, Module};

struct Table {
    /// name hash to the first function whose name has it
    first: HashMap<u64, Entry>,
    /// how many of the module's functions are in `first`
    seen: usize,
}

#[derive(Clone, Copy)]
enum Entry {
    Kernel(Kernel),
    Other(FuncId),
}

impl Entry {
    fn new(module: &Module, slot: usize) -> Self {
        let id = FuncId(slot as u32);
        match module.kernel(id) {
            Some(kernel) => Self::Kernel(kernel),
            None => Self::Other(id),
        }
    }

    fn id(self) -> FuncId {
        match self {
            Self::Kernel(kernel) => kernel.fid(),
            Self::Other(id) => id,
        }
    }
}

thread_local! {
    static TABLE: RefCell<Option<Table>> = const { RefCell::new(None) };
}

/// The table's lifetime: one module's pipeline.
pub(crate) struct Scope(());

impl Scope {
    pub(crate) fn enter() -> Scope {
        TABLE.with_borrow_mut(|t| {
            *t = Some(Table {
                first: HashMap::default(),
                seen: 0,
            });
        });
        Scope(())
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        TABLE.with_borrow_mut(|t| *t = None);
    }
}

/// Whether a pipeline is running on this thread, so functions are only
/// ever appended to its module.
pub(crate) fn appending() -> bool {
    TABLE.with_borrow(Option::is_some)
}

/// Every name a pass looks up with [`find`]: a declaration lowering
/// made that no instruction names yet may still be found here and
/// called, so the declarations that drop unnamed ones before the
/// pipeline keep these.
pub const LOOKED_UP_BY_NAME: [&str; 70] = [
    "__torajs_any_length_get",
    "__torajs_anyv_box_from_pair",
    "__torajs_anyv_rc_dec",
    "__torajs_anyv_rc_inc",
    "__torajs_anyv_unbox_tag",
    "__torajs_anyv_unbox_value",
    "__torajs_arr_drop",
    "__torajs_arr_drop_any",
    "__torajs_arr_drop_scalar",
    "__torajs_arr_mark_arguments",
    "__torajs_closure_drop_props_slow",
    "__torajs_cycle_buffer",
    "__torajs_f64_to_str",
    "__torajs_i64_to_str",
    "__torajs_i64_to_str_into",
    "__torajs_io_sink_to_stderr",
    "__torajs_io_sink_to_stdout",
    "__torajs_map_drop",
    "__torajs_map_entry_get",
    "__torajs_map_entry_get_f64",
    "__torajs_map_find_str",
    "__torajs_map_get_f64",
    "__torajs_map_set_str",
    "__torajs_map_size",
    "__torajs_obj_alloc",
    "__torajs_obj_buffer_slow",
    "__torajs_obj_drop_sized",
    "__torajs_obj_field_get_exotic",
    "__torajs_obj_field_set_exotic",
    "__torajs_obj_free_cell",
    "__torajs_obj_props_drop_slow",
    "__torajs_print_f64",
    "__torajs_print_f64_inline",
    "__torajs_print_i64",
    "__torajs_print_i64_inline",
    "__torajs_rc_inc",
    "__torajs_regex_test",
    "__torajs_split_part_concat_lit",
    "__torajs_split_part_concat_lit_into",
    "__torajs_str_alloc_capacity",
    "__torajs_str_alloc_capacity_utf16",
    "__torajs_str_append",
    "__torajs_str_append_lit",
    "__torajs_str_append_substr",
    "__torajs_str_char_code_at",
    "__torajs_str_concat",
    "__torajs_str_concat_f64",
    "__torajs_str_concat_i64",
    "__torajs_str_concat_i64_into",
    "__torajs_str_concat_lit",
    "__torajs_str_drop",
    "__torajs_str_ends_with",
    "__torajs_str_eq",
    "__torajs_str_includes",
    "__torajs_str_index_of",
    "__torajs_str_match_len",
    "__torajs_str_null_check",
    "__torajs_str_prepend_lit",
    "__torajs_str_print",
    "__torajs_str_starts_with",
    "__torajs_substr_concat_lit",
    "__torajs_substr_concat_lit_into",
    "__torajs_substr_concat_str_substr",
    "__torajs_substr_concat_substr_str",
    "__torajs_substr_concat_substr_substr",
    "__torajs_substr_drop",
    "__torajs_substr_prepend_lit",
    "__torajs_substr_print",
    "__torajs_throw_check",
    "__torajs_weakref_target_dying",
];

fn hash(name: &str) -> u64 {
    BuildHasherDefault::<IdHasher>::default().hash_one(name)
}

fn scan(module: &Module, name: &str) -> Option<Entry> {
    let at = module.funcs.iter().position(|f| f.name == name)?;
    Some(Entry::new(module, at))
}

/// The first function of `module` named `name`.
pub(crate) fn find(module: &Module, name: &str) -> Option<FuncId> {
    lookup(module, name).map(Entry::id)
}

/// The first function named `name`, when lowering marked it as a kernel.
pub(crate) fn find_kernel(module: &Module, name: &str) -> Option<Kernel> {
    match lookup(module, name)? {
        Entry::Kernel(kernel) => Some(kernel),
        Entry::Other(_) => None,
    }
}

/// Whether the first function named `name` already belongs to another origin.
pub(crate) fn has_non_kernel(module: &Module, name: &str) -> bool {
    matches!(lookup(module, name), Some(Entry::Other(_)))
}

fn lookup(module: &Module, name: &str) -> Option<Entry> {
    let funcs = &module.funcs;
    let hit = TABLE.with_borrow_mut(|t| {
        let t = t.as_mut()?;
        t.first.reserve(funcs.len().saturating_sub(t.seen));
        for (i, f) in funcs.iter().enumerate().skip(t.seen) {
            t.first
                .entry(hash(&f.name))
                .or_insert_with(|| Entry::new(module, i));
        }
        t.seen = funcs.len();
        Some(t.first.get(&hash(name)).copied())
    });
    let found = match hit {
        Some(None) => None,
        Some(Some(entry)) if funcs[entry.id().0 as usize].name == name => Some(entry),
        _ => scan(module, name),
    };
    if found.is_none() && torajs_core::ssa::compact::was_removed(name) {
        eprintln!("[pre-egraph-compact] looked up a removed declaration: {name}");
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_core::ssa::{Function, Type};

    fn module(names: &[&str]) -> Module {
        let mut m = Module::default();
        for n in names {
            m.funcs.push(Function::new(*n, Type::Void));
        }
        m
    }

    #[test]
    fn the_table_answers_as_the_list_does() {
        let names = ["a", "b", "a", "c"];
        let mut m = module(&names);
        let _s = Scope::enter();
        for n in ["a", "b", "c", "d"] {
            assert_eq!(find(&m, n), scan(&m, n).map(Entry::id), "{n}");
        }
        m.funcs.push(Function::new("d", Type::Void));
        assert_eq!(find(&m, "d"), Some(FuncId(4)));
    }

    #[test]
    fn without_a_scope_the_list_is_read() {
        let m = module(&["x", "y"]);
        assert_eq!(find(&m, "y"), Some(FuncId(1)));
        assert_eq!(find(&m, "z"), None);
    }

    #[test]
    fn a_same_named_non_kernel_keeps_the_first_slot() {
        let mut m = module(&["same"]);
        let later = Kernel::declare_outside_table(&mut m, Function::new("same", Type::Void));
        let other = Kernel::declare_outside_table(&mut m, Function::new("kernel", Type::Void));
        let verify = |module: &Module| {
            assert_eq!(find(module, "same"), Some(FuncId(0)));
            assert_eq!(find_kernel(module, "same"), None);
            assert!(has_non_kernel(module, "same"));
            assert!(!has_non_kernel(module, "missing"));
            assert_eq!(module.kernel(later.fid()), Some(later));
            assert_eq!(find_kernel(module, "kernel"), Some(other));
        };
        verify(&m);
        let _scope = Scope::enter();
        verify(&m);
        TABLE.with_borrow_mut(|table| {
            table
                .as_mut()
                .unwrap()
                .first
                .insert(hash("kernel"), Entry::Other(FuncId(0)));
        });
        assert_eq!(find_kernel(&m, "kernel"), Some(other));
    }
}
