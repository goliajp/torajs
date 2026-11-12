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
//! every slot of the `.then` twin table (the runtime reads it), each async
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
//! or of a `__torajs_fn_<i>` / `__torajs_boxed_<i>` alias, and
//! `GlobalRef` of a class's or a literal's vtable, which reaches every
//! slot of it ([`super::reach_tables`]).

use super::id_hash::HashMap;
use super::{FuncId, InstKind, Module};

const FN_ADDR_ALIAS_PREFIXES: [&str; 2] = ["__torajs_fn_", "__torajs_boxed_"];

/// The bodies a symbol name resolves to.
struct Names<'m> {
    bodies: HashMap<&'m str, Vec<usize>>,
    /// The bodies whose name is another one behind Mach-O's leading
    /// underscore, keyed by that other name.
    underscored: HashMap<&'m str, Vec<usize>>,
    /// The slots of each vtable a `GlobalRef` may name, by symbol.
    tables: HashMap<String, Vec<usize>>,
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
            tables: super::reach_tables::by_symbol(module),
            n: module.funcs.len(),
        }
    }

    fn resolve(&self, name: &str, out: &mut Vec<usize>) {
        out.extend(self.bodies.get(name).into_iter().flatten());
        out.extend(self.tables.get(name).into_iter().flatten());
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

/// Why the walk reached a function: a root of some kind, or a call /
/// address / name in another reached body.
#[derive(Clone, Copy, Debug)]
pub enum Why {
    Root(&'static str),
    Vtable(usize),
    Row(usize),
    From(usize),
}

type Seed = (usize, Why);

/// The roots listed in the module doc, each with why it is one.
fn roots(module: &Module, names: &Names, rows: RowRoots, extern_names: &[&str]) -> Vec<Seed> {
    let mut out: Vec<Seed> = Vec::new();
    let tag = |out: &mut Vec<Seed>, ids: &mut Vec<usize>, why: Why| {
        out.extend(ids.drain(..).map(|i| (i, why)));
    };
    let mut ids = Vec::new();
    names.resolve("main", &mut ids);
    for name in extern_names {
        names.resolve(name, &mut ids);
    }
    tag(&mut out, &mut ids, Why::Root("main / runtime symbol"));
    ids.extend(module.kept_fns.iter().map(|f| f.0 as usize));
    tag(&mut out, &mut ids, Why::Root("kept_fns"));
    for (v, vt) in module.vtable_globals.iter().enumerate() {
        if super::reach_tables::read_by_runtime(vt) {
            ids.extend(vt.fn_ids.iter().flatten().map(|f| f.0 as usize));
            tag(&mut out, &mut ids, Why::Vtable(v));
        }
    }
    for s in &module.suspend_fns {
        ids.extend([s.resume, s.drop, s.trace].map(|f| f.0 as usize));
    }
    tag(&mut out, &mut ids, Why::Root("suspend frame"));
    let RowRoots::Adapters(twins) = rows else {
        return out;
    };
    for (row, cl) in module.class_layouts.iter().enumerate() {
        let keeps_twin = twins.get(row).copied().unwrap_or(true);
        for m in &cl.methods {
            ids.push(m.adapter_fid.0 as usize);
            ids.extend(
                m.twin_adapter_fid
                    .filter(|_| keeps_twin)
                    .map(|f| f.0 as usize),
            );
        }
        tag(&mut out, &mut ids, Why::Row(row));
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
    /// Per reached function, the first reason the walk found.
    why: Vec<Option<Why>>,
    seeds: Vec<Seed>,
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
            why: vec![None; module.funcs.len()],
            seeds: Vec::new(),
        };
        r.grow(stack);
        r
    }

    /// Every root seed so far (a function may be seeded more than
    /// once), and what function `i` names: for a diagnosis that wants
    /// every road to a body, not the first.
    pub fn seeds_and_edges(&self) -> (Vec<(usize, Why)>, Vec<Vec<usize>>) {
        let none = vec![false; self.seen.len()];
        let edges = (0..self.seen.len())
            .map(|i| {
                let mut out = Vec::new();
                if self.seen[i] {
                    successors(self.module, &self.names, i, &none, &mut out);
                }
                out
            })
            .collect();
        (self.seeds.clone(), edges)
    }

    fn grow(&mut self, mut stack: Vec<Seed>) {
        let n = self.seen.len();
        self.seeds.extend(stack.iter().copied());
        let mut next = Vec::new();
        while let Some((i, why)) = stack.pop() {
            if i >= n || self.seen[i] {
                continue;
            }
            self.seen[i] = true;
            self.why[i] = Some(why);
            successors(self.module, &self.names, i, &self.seen, &mut next);
            stack.extend(next.drain(..).map(|j| (j, Why::From(i))));
        }
    }

    /// The reasons from function `i` back to its root, `i` first.
    pub fn why_chain(&self, mut i: usize) -> Vec<(usize, Why)> {
        let mut chain = Vec::new();
        while let Some(why) = self.why.get(i).copied().flatten() {
            chain.push((i, why));
            match why {
                Why::From(p) => i = p,
                _ => break,
            }
        }
        chain
    }

    /// Root both columns of class-layout row `row` as well.
    pub fn keep_row(&mut self, row: usize) {
        let methods = self.module.class_layouts.get(row).map(|cl| &cl.methods);
        let columns = methods.into_iter().flatten();
        let columns =
            columns.flat_map(|m| std::iter::once(m.adapter_fid).chain(m.twin_adapter_fid));
        self.grow(columns.map(|f| (f.0 as usize, Why::Row(row))).collect());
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

/// [`prune_unreachable`] for a decided `live`. The vtables no
/// remaining body names go too: the walk rooted none of their slots.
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
    super::reach_tables::drop_unnamed(module);
    removed
}

#[cfg(test)]
#[path = "reach_tests.rs"]
mod tests;
