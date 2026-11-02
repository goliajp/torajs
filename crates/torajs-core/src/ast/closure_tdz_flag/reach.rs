//! Which named functions of a list a call ahead of a declaration can
//! reach, and the first statement of the list that can run.

use std::collections::{HashMap, HashSet};

use super::super::source_dunder_idents::is_program_binding;
use super::super::{Ast, ExprId, Stmt};
use super::at;
use crate::ast_refs::{idents_in_expr, idents_in_stmt};

/// The named functions of the list (path indices) a call ahead of the
/// declaration at path `j` can reach: named from the statements before
/// it or from its initializer `init`, then transitively from the bodies
/// of the functions reached (a closure held in a body counts with the
/// body). Function declarations ahead of `j` contribute nothing by
/// standing there — hoisted and inert, they run only when called.
/// Compiler-minted (`__`) functions are not user functions a program
/// names; a module's own function the resolver renamed is.
pub(super) fn reachable_fns(
    ast: &Ast,
    stmts: &[Stmt],
    paths: &[Vec<usize>],
    j: usize,
    init: Option<ExprId>,
) -> Vec<usize> {
    let fns: HashMap<&str, usize> = paths
        .iter()
        .enumerate()
        .filter_map(|(i, p)| match at(stmts, p) {
            Stmt::FnDecl { name, .. } if is_program_binding(ast, name) => Some((name.as_str(), i)),
            _ => None,
        })
        .collect();
    if fns.is_empty() {
        return Vec::new();
    }
    let none: HashSet<String> = HashSet::new();
    let mut names: HashSet<String> = HashSet::new();
    for p in &paths[..j] {
        let s = at(stmts, p);
        if !matches!(s, Stmt::FnDecl { .. }) {
            idents_in_stmt(ast, s, &none, &mut names);
        }
    }
    if let Some(init) = init {
        idents_in_expr(ast, init, &none, &mut names);
    }
    let mut reached: Vec<usize> = Vec::new();
    let mut work: Vec<usize> = fns
        .iter()
        .filter(|(n, _)| names.contains(**n))
        .map(|(_, i)| *i)
        .collect();
    while let Some(i) = work.pop() {
        if reached.contains(&i) {
            continue;
        }
        reached.push(i);
        let mut body: HashSet<String> = HashSet::new();
        idents_in_stmt(ast, at(stmts, &paths[i]), &none, &mut body);
        work.extend(
            fns.iter()
                .filter(|(n, _)| body.contains(**n))
                .map(|(_, k)| *k),
        );
    }
    reached.sort_unstable();
    reached
}

/// The first path whose statement can run — a function declaration is
/// hoisted and runs only when called, so a flag declared ahead of this
/// statement is initialized before any body reads it.
pub(super) fn first_runnable(stmts: &[Stmt], paths: &[Vec<usize>]) -> usize {
    paths
        .iter()
        .position(|p| !matches!(at(stmts, p), Stmt::FnDecl { .. }))
        .unwrap_or(0)
}
