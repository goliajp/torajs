//! Which of a list's declarations must route on their own, before
//! [`super::components`] closes the set under reference edges.

use std::collections::HashSet;

use super::pad;
use crate::ast::{Ast, Stmt};

/// A declaration with a free variable that is not a peer must route,
/// unless only its defaults read the scope and every call can pad them.
///
/// So must one reading `new.target` (§9.4.5 GetNewTarget: the
/// constructor under `new`). Its value is the [[Construct]] target, and
/// the lifted declaration has no construct face to receive it; the
/// function-expression lane has one (`new_target_param::fn_expr`), which
/// the rewrite binds.
pub(super) fn must_route(
    ast: &Ast,
    stmts: &[Stmt],
    sites: &[usize],
    free: &[Vec<String>],
    prebound: &[Vec<String>],
    peers: &HashSet<&str>,
    in_block: bool,
) -> Vec<bool> {
    (0..sites.len())
        .map(|k| {
            reads_new_target(ast, &stmts[sites[k]])
                || free[k].iter().any(|n| !peers.contains(n.as_str()))
                    && (in_block
                        || !pad::pad_reads_scope(ast, stmts, sites[k], &prebound[k], peers))
        })
        .collect()
}

fn reads_new_target(ast: &Ast, site: &Stmt) -> bool {
    let Stmt::FnDecl { body, .. } = site else {
        unreachable!("site is a FnDecl");
    };
    let mut reads = Vec::new();
    crate::ast::new_target_param::collect_stmts(ast, body, &mut reads);
    !reads.is_empty()
}
