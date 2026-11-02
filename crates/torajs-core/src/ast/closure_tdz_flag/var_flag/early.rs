//! The sites of a `var` that can run before its declaration does: the
//! list's own statements ahead of it and its initializer (`direct`, they
//! run first for certain), and the bodies those can call into
//! (`deferred`) — a closure or a class body made ahead of it unless
//! nothing between its creation and the declaration can call it, and
//! the named functions a call ahead of it can reach.

use std::collections::HashSet;

use super::super::super::desugar_generators_tdz_flag::{
    Site, closure_shadows, collect_sites_expr, collect_sites_stmt,
};
use super::super::super::tdz_reads::collect_bound_names;
use super::super::super::{Ast, ExprId, Stmt};
use super::super::reach::reachable_fns;
use super::super::{at, stmt_inert};

#[derive(Default)]
pub(super) struct Early {
    pub(super) direct: Vec<Site>,
    pub(super) deferred: Vec<Site>,
}

impl Early {
    pub(super) fn written(&self) -> bool {
        self.direct
            .iter()
            .chain(&self.deferred)
            .any(|s| !matches!(s, Site::Read(_)))
    }

    pub(super) fn deferred_reads(&self) -> Vec<ExprId> {
        reads(&self.deferred)
    }

    pub(super) fn all_reads(&self) -> Vec<ExprId> {
        let mut v = reads(&self.direct);
        v.extend(reads(&self.deferred));
        v
    }

    /// Every early write and update.
    pub(super) fn all_writes(&self) -> Vec<Site> {
        (self.direct.iter().chain(&self.deferred))
            .filter_map(|s| match *s {
                Site::Read(_) => None,
                Site::Write { assign, value } => Some(Site::Write { assign, value }),
                Site::Incr {
                    node,
                    is_inc,
                    is_prefix,
                } => Some(Site::Incr {
                    node,
                    is_inc,
                    is_prefix,
                }),
            })
            .collect()
    }
}

fn reads(sites: &[Site]) -> Vec<ExprId> {
    sites
        .iter()
        .filter_map(|s| match s {
            Site::Read(e) => Some(*e),
            _ => None,
        })
        .collect()
}

fn key(s: &Site) -> ExprId {
    match s {
        Site::Read(e) => *e,
        Site::Write { assign, .. } => *assign,
        Site::Incr { node, .. } => *node,
    }
}

/// Every site of `name` that can run before the declaration at path `j`
/// (initializer `init`) has.
pub(super) fn early_sites(
    ast: &Ast,
    stmts: &[Stmt],
    paths: &[Vec<usize>],
    j: usize,
    name: &str,
    init: ExprId,
) -> Early {
    let inert: Vec<bool> = paths[..=j]
        .iter()
        .map(|p| stmt_inert(ast, at(stmts, p)))
        .collect();
    let mut early = Early::default();
    for (i, p) in paths[..j].iter().enumerate() {
        let s = at(stmts, p);
        let mut bound: HashSet<&str> = HashSet::new();
        collect_bound_names(s, &mut bound);
        // a standing function declaration runs only when called
        if matches!(s, Stmt::FnDecl { .. }) || bound.contains(name) {
            continue;
        }
        let mut all = Vec::new();
        collect_sites_stmt(ast, s, name, true, false, &mut all);
        let mut held = Vec::new();
        collect_sites_stmt(ast, s, name, false, false, &mut held);
        class_sites(ast, s, name, &mut held);
        split(&mut early, all, held, !inert[i..].iter().all(|b| *b));
    }
    let mut all = Vec::new();
    collect_sites_expr(ast, init, name, true, false, &mut all);
    let mut held = Vec::new();
    collect_sites_expr(ast, init, name, false, false, &mut held);
    split(&mut early, all, held, !inert[j]);
    for g in reachable_fns(ast, stmts, paths, j, Some(init)) {
        collect_sites_stmt(
            ast,
            at(stmts, &paths[g]),
            name,
            false,
            true,
            &mut early.deferred,
        );
    }
    early
}

/// Every site of `name` in the list: its statements, the bodies they
/// make and the named functions standing in it.
pub(super) fn every_site(ast: &Ast, stmts: &[Stmt], name: &str) -> Early {
    let mut early = Early::default();
    for s in stmts {
        collect_sites_stmt(ast, s, name, true, true, &mut early.direct);
        class_sites(ast, s, name, &mut early.direct);
    }
    let mut seen: HashSet<ExprId> = HashSet::new();
    early.direct.retain(|s| seen.insert(key(s)));
    early
}

/// `all` holds every site of a statement, `held` those inside the bodies
/// it makes; the rest run with the statement itself.
fn split(early: &mut Early, all: Vec<Site>, held: Vec<Site>, can_run: bool) {
    let in_body: HashSet<ExprId> = held.iter().map(key).collect();
    early
        .direct
        .extend(all.into_iter().filter(|s| !in_body.contains(&key(s))));
    if can_run {
        early.deferred.extend(held);
    }
}

/// The sites in the bodies a class declaration makes: its constructor,
/// methods and static blocks, any of which may run once the class
/// exists.
fn class_sites(ast: &Ast, s: &Stmt, name: &str, out: &mut Vec<Site>) {
    let Stmt::ClassDecl {
        ctor,
        methods,
        static_methods,
        static_init,
        ..
    } = s
    else {
        return;
    };
    let bodies = (ctor.iter().map(|c| (&c.params[..], &c.body[..])))
        .chain((methods.iter().chain(static_methods)).map(|m| (&m.params[..], &m.body[..])))
        .chain(static_init.iter().filter_map(|i| match i {
            super::super::super::StaticInit::Block(b) => Some((&[][..], &b[..])),
            super::super::super::StaticInit::Field(_) => None,
        }));
    for (params, body) in bodies {
        if closure_shadows(params, body, name) {
            continue;
        }
        for b in body {
            collect_sites_stmt(ast, b, name, true, false, out);
        }
    }
}
