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

use torajs_core::ssa::{FuncId, Function, Module};

struct Table {
    /// name hash to the first function whose name has it
    first: HashMap<u64, u32>,
    /// how many of the module's functions are in `first`
    seen: usize,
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

fn hash(name: &str) -> u64 {
    BuildHasherDefault::<IdHasher>::default().hash_one(name)
}

fn scan(funcs: &[Function], name: &str) -> Option<FuncId> {
    let at = funcs.iter().position(|f| f.name == name)?;
    Some(FuncId(at as u32))
}

/// The first function of `module` named `name`.
pub(crate) fn find(module: &Module, name: &str) -> Option<FuncId> {
    let funcs = &module.funcs;
    let hit = TABLE.with_borrow_mut(|t| {
        let t = t.as_mut()?;
        t.first.reserve(funcs.len().saturating_sub(t.seen));
        for (i, f) in funcs.iter().enumerate().skip(t.seen) {
            t.first.entry(hash(&f.name)).or_insert(i as u32);
        }
        t.seen = funcs.len();
        Some(t.first.get(&hash(name)).copied())
    });
    match hit {
        Some(None) => None,
        Some(Some(i)) if funcs[i as usize].name == name => Some(FuncId(i)),
        _ => scan(funcs, name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_core::ssa::Type;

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
            assert_eq!(find(&m, n), scan(&m.funcs, n), "{n}");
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
}
