//! The bodies a symbol name resolves to, for the reach walk
//! ([`super::reach`]): a body's own name, a vtable's symbol (every slot
//! of the table), a `__torajs_fn_<i>` / `__torajs_boxed_<i>` alias, and
//! a declaration's Mach-O spelling.

use super::id_hash::HashMap;
use super::{GlobalTarget, Module};

const FN_ADDR_ALIAS_PREFIXES: [&str; 2] = ["__torajs_fn_", "__torajs_boxed_"];

/// The bodies a symbol name resolves to.
pub(super) struct Names<'m> {
    bodies: HashMap<&'m str, Vec<usize>>,
    /// The bodies whose name is another one behind Mach-O's leading
    /// underscore, keyed by that other name.
    underscored: HashMap<&'m str, Vec<usize>>,
    /// The slots of each dispatch table, by class.
    tables: HashMap<&'m str, Vec<usize>>,
    n: usize,
}

impl<'m> Names<'m> {
    pub(super) fn of(module: &'m Module) -> Names<'m> {
        let mut bodies: HashMap<&str, Vec<usize>> = HashMap::default();
        let mut underscored: HashMap<&str, Vec<usize>> = HashMap::default();
        for (i, f) in module.funcs.iter().enumerate() {
            if !f.is_declaration() {
                bodies.entry(f.name.as_str()).or_default().push(i);
                if let Some(rest) = f.name.strip_prefix('_') {
                    underscored.entry(rest).or_default().push(i);
                }
            }
        }
        Names {
            bodies,
            underscored,
            tables: super::reach_tables::by_class(module),
            n: module.funcs.len(),
        }
    }

    pub(super) fn resolve(&self, name: &str, out: &mut Vec<usize>) {
        self.resolve_name(name, super::reach_tables::legacy_class(name), out);
    }

    pub(super) fn resolve_global(&self, target: &GlobalTarget, out: &mut Vec<usize>) {
        // a data global addresses no body and no table
        if let Some(name) = target.legacy_name() {
            self.resolve_name(&name, super::reach_tables::class_of(target), out);
        }
    }

    fn resolve_name(&self, name: &str, class: Option<&str>, out: &mut Vec<usize>) {
        out.extend(self.bodies.get(name).into_iter().flatten());
        if let Some(class) = class {
            out.extend(self.tables.get(class).into_iter().flatten());
        }
        let alias = FN_ADDR_ALIAS_PREFIXES
            .iter()
            .find_map(|p| name.strip_prefix(p))
            .and_then(|t| t.parse::<usize>().ok());
        out.extend(alias.filter(|&i| i < self.n));
    }

    /// [`Self::resolve`] of a declaration's name, and of its Mach-O
    /// spelling.
    pub(super) fn resolve_declared(&self, name: &str, out: &mut Vec<usize>) {
        self.resolve(name, out);
        out.extend(self.underscored.get(name).into_iter().flatten());
    }
}
