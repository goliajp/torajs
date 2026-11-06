//! Which functions with a body the program can reach, judged on the
//! module as lowering leaves it, and the removal of the other bodies
//! before the optimizer and the code generator spend time on them.
//!
//! The judgment is the link's user dead-strip moved forward: the same
//! roots and the same edges, read off the instructions instead of off
//! the relocations the code generator would emit for them. A removed
//! function keeps its slot (every `FuncId` stays valid) and becomes a
//! declaration, so a reference this walk missed surfaces as an
//! undefined symbol at link time rather than as a call into nothing.
//!
//! Roots: every function named `main` (the entry wrapper calls the
//! renamed one), the functions kept for what they call (`kept_fns`),
//! every vtable slot (the `.then` twin table included), each async
//! frame descriptor's resume / drop / trace, each class-method row's
//! adapter and, where the caller says the row keeps it, its twin (or,
//! for a caller that judges the rows itself, no row column until it
//! says so: [`RowRoots`]), and every function named like a runtime
//! symbol the code generator references by a constant of its own
//! (`extern_names`).
//!
//! Edges: `Call`, `FnAddr` and `BoxedEntryAddr` of a function with a
//! body; of a declaration, the bodies its symbol spells (with and
//! without Mach-O's leading underscore); `GlobalRef` of a body's name
//! or of a `__torajs_fn_<i>` / `__torajs_boxed_<i>` alias.

use super::id_hash::HashMap;
use super::{FuncId, InstKind, Module};

const FN_ADDR_ALIAS_PREFIXES: [&str; 2] = ["__torajs_fn_", "__torajs_boxed_"];

/// The bodies a symbol name resolves to.
struct Names<'m> {
    bodies: HashMap<&'m str, Vec<usize>>,
    /// The bodies whose name is another one behind Mach-O's leading
    /// underscore, keyed by that other name.
    underscored: HashMap<&'m str, Vec<usize>>,
    n: usize,
}

impl<'m> Names<'m> {
    fn of(module: &'m Module) -> Names<'m> {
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
            n: module.funcs.len(),
        }
    }

    fn resolve(&self, name: &str, out: &mut Vec<usize>) {
        out.extend(self.bodies.get(name).into_iter().flatten());
        let alias = FN_ADDR_ALIAS_PREFIXES
            .iter()
            .find_map(|p| name.strip_prefix(p))
            .and_then(|t| t.parse::<usize>().ok());
        out.extend(alias.filter(|&i| i < self.n));
    }

    /// [`Self::resolve`] of a declaration's name, and of its Mach-O
    /// spelling.
    fn resolve_declared(&self, name: &str, out: &mut Vec<usize>) {
        self.resolve(name, out);
        out.extend(self.underscored.get(name).into_iter().flatten());
    }
}

/// What function `i` reaches: a body, through its instructions (a
/// function they name is resolved when it is visited); a declaration,
/// the bodies its symbol spells, with and without Mach-O's leading
/// underscore. Each function is visited once, so a declaration called
/// a thousand times is resolved once.
fn successors(module: &Module, names: &Names, i: usize, seen: &[bool], out: &mut Vec<usize>) {
    let f = &module.funcs[i];
    if f.is_declaration() {
        names.resolve_declared(&f.name, out);
        return;
    }
    // every instruction of every reached body is looked at, a large
    // `main` included: plain loops, one match per instruction
    for b in &f.blocks {
        for inst in &b.insts {
            match &inst.kind {
                InstKind::Call(g, _) | InstKind::FnAddr(g) | InstKind::BoxedEntryAddr(g) => {
                    let g = g.0 as usize;
                    if !seen.get(g).copied().unwrap_or(true) {
                        out.push(g);
                    }
                }
                InstKind::GlobalRef(name) => names.resolve(name, out),
                _ => {}
            }
        }
    }
}

/// Which columns of the class-method rows are roots.
#[derive(Clone, Copy)]
pub enum RowRoots<'a> {
    /// Every adapter, and the twin of each row `row` where `twins[row]`
    /// (absent: it is).
    Adapters(&'a [bool]),
    /// None: the caller roots a row's columns with [`Reach::keep_row`].
    Unjudged,
}

/// The roots listed in the module doc.
fn roots(module: &Module, names: &Names, rows: RowRoots, extern_names: &[&str]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    names.resolve("main", &mut out);
    for name in extern_names {
        names.resolve(name, &mut out);
    }
    out.extend(module.kept_fns.iter().map(|f| f.0 as usize));
    let slots = module.vtable_globals.iter().flat_map(|vt| vt.fn_ids.iter());
    out.extend(slots.flatten().map(|f| f.0 as usize));
    for s in &module.suspend_fns {
        out.extend([s.resume, s.drop, s.trace].map(|f| f.0 as usize));
    }
    let RowRoots::Adapters(twins) = rows else {
        return out;
    };
    for (row, cl) in module.class_layouts.iter().enumerate() {
        let keeps_twin = twins.get(row).copied().unwrap_or(true);
        for m in &cl.methods {
            out.push(m.adapter_fid.0 as usize);
            out.extend(
                m.twin_adapter_fid
                    .filter(|_| keeps_twin)
                    .map(|f| f.0 as usize),
            );
        }
    }
    out
}

/// The walk from the roots, which a caller can grow with more roots as
/// it learns them: whether a class-method row can be invoked depends
/// on what the reached bodies do, and rooting one reaches more bodies.
pub struct Reach<'m> {
    module: &'m Module,
    names: Names<'m>,
    seen: Vec<bool>,
}

impl<'m> Reach<'m> {
    /// The walk from the roots listed in the module doc.
    pub fn new(module: &'m Module, rows: RowRoots, extern_names: &[&str]) -> Reach<'m> {
        let names = Names::of(module);
        let stack = roots(module, &names, rows, extern_names);
        let mut r = Reach {
            module,
            names,
            seen: vec![false; module.funcs.len()],
        };
        r.grow(stack);
        r
    }

    fn grow(&mut self, mut stack: Vec<usize>) {
        let n = self.seen.len();
        while let Some(i) = stack.pop() {
            if i >= n || self.seen[i] {
                continue;
            }
            self.seen[i] = true;
            successors(self.module, &self.names, i, &self.seen, &mut stack);
        }
    }

    /// Root the adapter column of class-layout row `row` as well.
    pub fn keep_adapters(&mut self, row: usize) {
        let methods = self.module.class_layouts.get(row).map(|cl| &cl.methods);
        let adapters = methods
            .into_iter()
            .flatten()
            .map(|m| m.adapter_fid.0 as usize);
        self.grow(adapters.collect());
    }

    /// Root both columns of class-layout row `row` as well.
    pub fn keep_row(&mut self, row: usize) {
        let methods = self.module.class_layouts.get(row).map(|cl| &cl.methods);
        let columns = methods.into_iter().flatten();
        let columns =
            columns.flat_map(|m| std::iter::once(m.adapter_fid).chain(m.twin_adapter_fid));
        self.grow(columns.map(|f| f.0 as usize).collect());
    }

    /// Whether function `i` has a body the walk reached.
    pub fn reaches(&self, i: usize) -> bool {
        self.seen.get(i).copied().unwrap_or(false) && !self.module.funcs[i].is_declaration()
    }

    /// Per function of the module: [`Self::reaches`].
    pub fn live(&self) -> Vec<bool> {
        (0..self.seen.len()).map(|i| self.reaches(i)).collect()
    }
}

/// Per function of `module`: whether it has a body the program can
/// reach (a declaration answers false).
pub fn reachable(module: &Module, twins: &[bool], extern_names: &[&str]) -> Vec<bool> {
    Reach::new(module, RowRoots::Adapters(twins), extern_names).live()
}

/// Turn every body [`reachable`] does not reach into a declaration,
/// and drop those functions from the pin facts' clusters (a function
/// that never runs is never on the stack). Answers the removed
/// functions.
pub fn prune_unreachable(
    module: &mut Module,
    twins: &[bool],
    extern_names: &[&str],
) -> Vec<FuncId> {
    let live = reachable(module, twins, extern_names);
    remove_unreached(module, &live)
}

/// [`prune_unreachable`] for a decided `live`.
pub fn remove_unreached(module: &mut Module, live: &[bool]) -> Vec<FuncId> {
    let mut removed = Vec::new();
    let mut gone = vec![false; live.len()];
    for (i, f) in module.funcs.iter_mut().enumerate() {
        if !live[i] && !f.is_declaration() {
            f.blocks.clear();
            removed.push(FuncId(i as u32));
            gone[i] = true;
        }
    }
    let gone = |f: &FuncId| gone.get(f.0 as usize).copied().unwrap_or(false);
    for fact in &mut module.pins {
        fact.cluster.retain(|f| !gone(f));
        fact.entries.retain(|f| !gone(f));
        fact.quiet.retain(|f| !gone(f));
    }
    module.pins.retain(|fact| !fact.cluster.is_empty());
    removed
}

#[cfg(test)]
#[path = "reach_tests.rs"]
mod tests;
