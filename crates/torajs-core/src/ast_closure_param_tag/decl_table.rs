//! The declarations the scope walk of [`super::slot_walk`] resolves
//! reads to, and the answer it gives: which declaration each `Ident`
//! read and assignment target names. Two declarations of one name are
//! two bindings (ECMA-262 ResolveBinding walks the environments one by
//! one), so everything the marking keys on a binding keys on these ids.

use crate::ast::{Ast, ExprId, Stmt};
use crate::ast_closure_param_tag::slot_bind::bound_of;
use crate::ast_closure_param_tag::slot_walk::Bound;
use std::collections::HashMap;

/// A declaration, by its index in [`Scopes::decls`].
pub(crate) type DeclId = u32;

/// A frame entry for a name the frame binds but that resolves to no
/// declaration the walk tracks: a capture the defining scope did not
/// resolve hides the top level as it did there.
pub(crate) const UNRESOLVED: DeclId = u32::MAX - 1;

/// An expression no walk reached.
const UNSEEN: DeclId = u32::MAX;

/// What declares a binding.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum DeclKind {
    /// a `let` / `const` / `var` / `using`, by its initializer
    Let(ExprId),
    /// a parameter, by its function and index
    Param(String, usize),
    /// a function declaration, by its name
    Fn(String),
    /// a binding the marking never keys on (a catch parameter, a loop
    /// head), or a function declaration another declaration of the
    /// same name in the same scope joins (`var f` beside `function f`):
    /// the binding no longer always holds the function itself
    Other,
}

pub(crate) struct Decl {
    pub(crate) kind: DeclKind,
    pub(crate) bound: Bound,
}

/// Where a declaration is written: every walk of a scope names it by
/// the same id.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) enum Site {
    Let(ExprId),
    Param(String, usize),
    Fn(String),
    /// a loop-head binding, by an expression of its loop and a slot
    Bind(ExprId, u8),
    /// a catch parameter, by its catch body's address
    Catch(usize),
}

#[derive(Default)]
pub(crate) struct DeclTable {
    pub(crate) decls: Vec<Decl>,
    ids: HashMap<Site, DeclId>,
}

impl DeclTable {
    /// The id of the declaration written at `site`. `joins` is the id
    /// the same scope already binds the name to: a second declaration
    /// of one name in one scope declares the same binding.
    pub(crate) fn declare(
        &mut self,
        site: Site,
        kind: DeclKind,
        bound: Bound,
        joins: Option<DeclId>,
    ) -> DeclId {
        let id = match self.ids.get(&site).copied() {
            Some(id) => id,
            None => {
                let id = match joins.filter(|j| *j != UNRESOLVED) {
                    Some(j) => {
                        let d = &mut self.decls[j as usize];
                        let is_fn = |k: &DeclKind| matches!(k, DeclKind::Fn(_));
                        if d.kind != kind && (is_fn(&d.kind) || is_fn(&kind)) {
                            d.kind = DeclKind::Other;
                        }
                        j
                    }
                    None => {
                        let bound = Bound::Other;
                        self.decls.push(Decl { kind, bound });
                        (self.decls.len() - 1) as DeclId
                    }
                };
                self.ids.insert(site, id);
                id
            }
        };
        let d = &mut self.decls[id as usize];
        d.bound = d.bound.max(bound);
        id
    }
}

/// Which declaration each read names.
pub(crate) struct Scopes {
    pub(crate) table: DeclTable,
    /// by `ExprId`: the declaration the first walk that reached the
    /// expression resolved it to
    of: Vec<DeclId>,
    /// the other declarations later walks resolved it to: a default a
    /// nested declaration keeps is read at each of its calls
    alt: HashMap<ExprId, Vec<DeclId>>,
    /// the lets bound to an arrow, with the declaration lifted out of
    /// it and the count of its leading synthetic params
    pub(crate) lifts: HashMap<DeclId, (String, usize)>,
}

impl Scopes {
    pub(crate) fn new(table: DeclTable, n: usize) -> Self {
        Scopes {
            table,
            of: vec![UNSEEN; n],
            alt: HashMap::new(),
            lifts: HashMap::new(),
        }
    }

    /// Clears the reads for another walk, keeping the declarations.
    pub(crate) fn restart(&mut self) {
        self.of.iter_mut().for_each(|d| *d = UNSEEN);
        self.alt.clear();
    }

    pub(crate) fn note(&mut self, e: ExprId, d: DeclId) {
        let slot = &mut self.of[e.0 as usize];
        if *slot == UNSEEN {
            *slot = d;
        } else if *slot != d {
            let more = self.alt.entry(e).or_default();
            if !more.contains(&d) {
                more.push(d);
            }
        }
    }

    /// Every declaration a walk resolved `e` to; `None` for a walk
    /// that resolved it to none (a global, a built-in).
    pub(crate) fn of(&self, e: ExprId) -> impl Iterator<Item = Option<DeclId>> + '_ {
        let first = self.of.get(e.0 as usize).copied().filter(|d| *d != UNSEEN);
        let more = self.alt.get(&e).into_iter().flatten().copied();
        first
            .into_iter()
            .chain(more)
            .map(|d| (d != UNRESOLVED).then_some(d))
    }

    pub(crate) fn decl(&self, d: DeclId) -> &Decl {
        &self.table.decls[d as usize]
    }

    /// Some walk resolved `e` to a binding a slot read initializes.
    pub(crate) fn slot_read(&self, e: ExprId) -> bool {
        self.of(e)
            .flatten()
            .any(|d| self.decl(d).bound == Bound::SlotRead)
    }

    /// The declarations the walks resolved `e` to.
    pub(crate) fn decls_of(&self, e: ExprId) -> impl Iterator<Item = DeclId> + '_ {
        self.of(e).flatten()
    }

    /// The declaration written at `site`, when a walk reached it.
    pub(crate) fn at(&self, site: &Site) -> Option<DeclId> {
        self.table.ids.get(site).copied()
    }

    /// The function declaration `e` reads, when every walk resolved it
    /// to that one declaration: a read some walk resolves elsewhere is
    /// not the function itself.
    pub(crate) fn fn_itself(&self, e: ExprId) -> Option<(DeclId, &str)> {
        let mut all = self.of(e);
        let d = all.next()??;
        let DeclKind::Fn(name) = &self.decl(d).kind else {
            return None;
        };
        all.all(|o| o == Some(d)).then_some((d, name.as_str()))
    }

    /// The function a call through `e` runs, with the count of its
    /// leading synthetic params: the function declaration `e` reads, or
    /// the one lifted out of the arrow the let `e` reads is bound to.
    pub(crate) fn named_fn(&self, e: ExprId) -> Option<(&str, usize)> {
        match self.fn_itself(e) {
            Some((_, n)) => Some((n, 0)),
            None => self.lifted_let(e),
        }
    }

    /// The declaration lifted out of the arrow the let `e` reads is
    /// bound to, when every walk resolved `e` to that let.
    pub(crate) fn lifted_let(&self, e: ExprId) -> Option<(&str, usize)> {
        let mut all = self.of(e);
        let d = all.next()??;
        let (n, shift) = self.lifts.get(&d)?;
        all.all(|o| o == Some(d)).then_some((n.as_str(), *shift))
    }
}

pub(crate) type Frame = HashMap<String, DeclId>;

/// Binds `name` in `frame` to the declaration at `site`; a second
/// declaration of a name the frame binds declares the same binding.
pub(crate) fn declare(
    table: &mut DeclTable,
    frame: &mut Frame,
    name: &str,
    (site, kind, bound): (Site, DeclKind, Bound),
) {
    let id = table.declare(site, kind, bound, frame.get(name).copied());
    frame.insert(name.to_string(), id);
}

/// The lexical declarations of one block.
pub(crate) fn declare_block(ast: &Ast, table: &mut DeclTable, frame: &mut Frame, stmts: &[&Stmt]) {
    let mut decls: Vec<&Stmt> = stmts.to_vec();
    while let Some(s) = decls.pop() {
        match s {
            Stmt::Multi(inner) => decls.extend(inner),
            Stmt::ExportDecl { inner: Some(i), .. } => decls.push(i),
            Stmt::LetDecl {
                name,
                init,
                type_ann,
                is_var: false,
                ..
            } => {
                let b = bound_of(ast, type_ann, *init);
                declare(
                    table,
                    frame,
                    name,
                    (Site::Let(*init), DeclKind::Let(*init), b),
                );
            }
            Stmt::UsingDecl { name, init, .. } => {
                let d = (Site::Let(*init), DeclKind::Let(*init), Bound::Other);
                declare(table, frame, name, d);
            }
            Stmt::FnDecl { name, .. } => {
                let d = (
                    Site::Fn(name.clone()),
                    DeclKind::Fn(name.clone()),
                    Bound::Other,
                );
                declare(table, frame, name, d);
            }
            _ => {}
        }
    }
}
