//! Which bodies the pipeline's facts still describe as analyzed.
//!
//! The analysis is a pure function of a function body and the module's
//! function names. A later reader of a body no pass has changed since
//! takes the facts as they are; for a changed body a reader either
//! analyzes it again, for the passes in between can make it more
//! precise (a guard float_demote or frem_guard inserts bounds the values
//! it dominates, a loop ctpop collapsed has no recurrence left to
//! widen), or, when they changed no block structure, takes the old
//! facts, which still hold because every pass keeps them id-valid (see
//! `interval::run`: a value redefined in place takes a subset of its old
//! values, a value whose meaning changes loses its fact). The block
//! structure is the block count and the count of unreachable
//! terminators: a guard adds blocks, a ctpop collapse empties the loop's
//! blocks in place and ends them unreachable. Each body is fingerprinted
//! when it is analyzed rather than cloned: a reader hashes the body it
//! holds and compares. The edge constraints kept beside the facts have
//! no such guarantee: a changed body has edges the old ranges do not
//! describe, so they are handed out on a matching fingerprint only.

use std::borrow::Cow;
use std::hash::{Hash, Hasher};

use crate::id_hash::{HashMap, IdHasher};

use torajs_core::ssa::{Function, Module, Terminator, ValueId};

use super::NumFact;
use super::refine::Constraints;

/// The facts a point evaluator can start from instead of analyzing.
pub type Seed<'a> = Option<&'a HashMap<ValueId, NumFact>>;

pub struct FactCache {
    names: Vec<String>,
    /// index-aligned with `Module::funcs`: the fingerprint of the body
    /// analyzed and its block structure, `None` for a declaration (no
    /// reader asks for one)
    bodies: Vec<Option<(u64, Shape)>>,
    /// index-aligned with `Module::funcs`: the edge constraints the
    /// analysis computed for the body, a pure function of it as well
    edges: Vec<Option<Constraints>>,
}

impl FactCache {
    /// The cache for `module` as analyzed under `names`, its function
    /// names; `edges` is index-aligned with `module.funcs`.
    pub fn new(module: &Module, names: Vec<String>, edges: Vec<Option<Constraints>>) -> Self {
        let bodies = module
            .funcs
            .iter()
            .map(|f| (!f.is_declaration()).then(|| (fingerprint(f), shape(f))))
            .collect();
        FactCache {
            names,
            bodies,
            edges,
        }
    }

    /// The function names the analysis ran under.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The function names the analysis ran under, kept for the passes
    /// after the cache's last reader.
    pub fn into_names(self) -> Vec<String> {
        self.names
    }

    /// `module`'s function names, and `cache` when it was built under
    /// those names (a pass that adds, drops or renames a function
    /// invalidates every entry). A matching cache lends its own copy
    /// of the names.
    pub fn for_module<'a>(
        cache: Option<&'a FactCache>,
        module: &Module,
    ) -> (Option<&'a FactCache>, Cow<'a, [String]>) {
        let names = module_names(cache.map(|c| c.names.as_slice()), module);
        let cache = cache.filter(|_| matches!(names, Cow::Borrowed(_)));
        (cache, names)
    }

    /// `facts`' entry for `module.funcs[idx]` when that body is the one
    /// analyzed.
    pub fn get<'f>(
        &self,
        facts: Option<&'f [HashMap<ValueId, NumFact>]>,
        idx: usize,
        func: &Function,
    ) -> Seed<'f> {
        if !self.is_analyzed(idx, func) {
            return None;
        }
        facts?.get(idx)
    }

    /// `facts`' entry for `module.funcs[idx]`, with the edge
    /// constraints while the body is the one analyzed; without them
    /// when passes since changed only its instructions (the facts stay
    /// sound for it, see `interval::run`); `None` when they added or
    /// removed blocks or ended some unreachable, which is how a pass
    /// tightens what analyzing the body again would find (a guard's
    /// branch, a collapsed loop).
    pub fn get_with_edges<'f>(
        &'f self,
        facts: Option<&'f [HashMap<ValueId, NumFact>]>,
        idx: usize,
        func: &Function,
    ) -> Option<(&'f HashMap<ValueId, NumFact>, Option<&'f Constraints>)> {
        let (print, analyzed) = self.bodies.get(idx).copied().flatten()?;
        if analyzed != shape(func) {
            return None;
        }
        let edges = (print == fingerprint(func))
            .then(|| self.edges.get(idx).and_then(Option::as_ref))
            .flatten();
        Some((facts?.get(idx)?, edges))
    }

    fn is_analyzed(&self, idx: usize, func: &Function) -> bool {
        self.bodies
            .get(idx)
            .copied()
            .flatten()
            .is_some_and(|(analyzed, _)| analyzed == fingerprint(func))
    }
}

/// `module`'s function names, index-aligned with `Module::funcs`:
/// `known` itself when it still spells them, a fresh copy otherwise.
/// Comparing costs no allocation; copying a module's names (the
/// runtime's declarations included) costs one per function. Inside the
/// pipeline, which only appends functions (`func_ids`), names read off
/// the same module still spell them while the count is the same.
pub fn module_names<'a>(known: Option<&'a [String]>, module: &Module) -> Cow<'a, [String]> {
    match known {
        Some(n) if spells(n, module) => Cow::Borrowed(n),
        _ => Cow::Owned(module.funcs.iter().map(|f| f.name.to_string()).collect()),
    }
}

fn spells(names: &[String], module: &Module) -> bool {
    names.len() == module.funcs.len()
        && (crate::func_ids::appending()
            || names
                .iter()
                .eq(module.funcs.iter().map(|f| f.name.as_str())))
}

/// A body's block count and its count of unreachable terminators.
type Shape = (usize, usize);

fn shape(func: &Function) -> Shape {
    let dead = func
        .blocks
        .iter()
        .filter(|b| matches!(b.term, Terminator::Unreachable))
        .count();
    (func.blocks.len(), dead)
}

/// A hash of everything the analysis reads from a body: its parameters,
/// value types, instructions and terminators. Value names and source
/// origins do not enter it.
fn fingerprint(func: &Function) -> u64 {
    let mut h = IdHasher::default();
    func.params.hash(&mut h);
    h.write_usize(func.values.len());
    for v in &func.values {
        v.ty.hash(&mut h);
    }
    h.write_usize(func.blocks.len());
    for block in &func.blocks {
        block.id.hash(&mut h);
        h.write_usize(block.insts.len());
        for inst in &block.insts {
            inst.result.hash(&mut h);
            inst.kind.hash(&mut h);
        }
        match &block.term {
            Terminator::Br(b) => {
                h.write_u8(0);
                b.hash(&mut h);
            }
            Terminator::CondBr {
                cond,
                then_blk,
                else_blk,
            } => {
                h.write_u8(1);
                cond.hash(&mut h);
                then_blk.hash(&mut h);
                else_blk.hash(&mut h);
            }
            Terminator::Ret(op) => {
                h.write_u8(2);
                op.hash(&mut h);
            }
            Terminator::Unreachable => h.write_u8(3),
        }
    }
    h.finish()
}
