//! The rewrite half of the closure TDZ flag — what each collected
//! [`Site`] becomes — split out of the parent under the file-size line.

use super::Site;
use crate::ast::clone_body::BodyCloner;
use crate::ast::dflt_param_tdz::tdz_throw_iife;
use crate::ast::{Ast, Expr, ExprId};

/// `flag ? undefined : <raise>` — the guard every site's rewrite
/// hangs off; its own value is never used.
fn guard(ast: &mut Ast, name: &str, flag: &str) -> ExprId {
    let cond = ast.add_expr(Expr::Ident(flag.to_string()));
    let then_branch = ast.add_expr(Expr::Ident("undefined".to_string()));
    let raise = tdz_throw_iife(ast, name, None);
    let else_branch = ast.add_expr(raise);
    ast.add_expr(Expr::Ternary {
        cond,
        then_branch,
        else_branch,
    })
}

/// Every site of one binding, `sites` in walk order. A write's dead
/// arm evaluates a copy of its right-hand side, so the sites inside it
/// are rewritten before the copy is made: the reads and updates first,
/// then the writes innermost first.
pub(in crate::ast) fn rewrite_sites(ast: &mut Ast, sites: Vec<Site>, name: &str, flag: &str) {
    let (writes, rest): (Vec<Site>, Vec<Site>) = sites
        .into_iter()
        .partition(|s| matches!(s, Site::Write { .. }));
    let mut done = Vec::new();
    for site in rest.into_iter().chain(writes.into_iter().rev()) {
        rewrite_site(ast, site, name, flag, &mut done);
    }
}

/// A copy of `value` for a dead arm. `done` holds the writes of the
/// same binding already rewritten, `(node, live arm)`: inside the copy
/// such a write is in its dead zone too, so the copy keeps its check
/// and dead arm (itself a copy) and its live arm reads the binding, the
/// guarded read's shape, in place of storing to it. Copying the whole
/// write would double the copy at every level of `x = x = v`.
pub(in crate::ast) fn dead_copy(ast: &mut Ast, value: ExprId, done: &[(ExprId, ExprId)]) -> ExprId {
    for &(node, live) in done {
        let Expr::Assign { target, .. } = ast.exprs[live.0 as usize] else {
            unreachable!("tdz flag: a rewritten write's live arm is the write")
        };
        set_live(ast, node, target);
    }
    let mut cloner = BodyCloner::new(ast);
    let copy = cloner.clone_expr(value);
    crate::ast::clone_body_tables::migrate(&mut cloner);
    for &(node, live) in done {
        set_live(ast, node, live);
    }
    copy
}

/// Point a rewritten write's live arm at `live`.
fn set_live(ast: &mut Ast, node: ExprId, live: ExprId) {
    match &mut ast.exprs[node.0 as usize] {
        Expr::Ternary { then_branch: l, .. } | Expr::Sequence { right: l, .. } => *l = live,
        _ => unreachable!("tdz flag: a rewritten write is a ternary or a sequence"),
    }
}

fn rewrite_site(
    ast: &mut Ast,
    site: Site,
    name: &str,
    flag: &str,
    done: &mut Vec<(ExprId, ExprId)>,
) {
    match site {
        Site::Read(eid) => {
            let left = guard(ast, name, flag);
            let right = ast.add_expr(Expr::Ident(name.to_string()));
            ast.exprs[eid.0 as usize] = Expr::Sequence { left, right };
        }
        Site::Write { assign, value } => {
            // `flag ? (x = v) : (v, raise)` — the right-hand side is
            // evaluated on both arms (§13.15.2 step 1.f precedes the
            // PutValue that throws), the dead arm on its own copy.
            let cond = ast.add_expr(Expr::Ident(flag.to_string()));
            let target = ast.add_expr(Expr::Ident(name.to_string()));
            let then_branch = ast.add_expr(Expr::Assign { target, value });
            let copy = dead_copy(ast, value, done);
            let raise = tdz_throw_iife(ast, name, Some(copy));
            let else_branch = ast.add_expr(raise);
            ast.exprs[assign.0 as usize] = Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            };
            done.push((assign, then_branch));
        }
        Site::Incr {
            node,
            is_inc,
            is_prefix,
        } => {
            let cond = ast.add_expr(Expr::Ident(flag.to_string()));
            let target = ast.add_expr(Expr::Ident(name.to_string()));
            let then_branch = ast.add_expr(Expr::PostIncr {
                target,
                is_inc,
                is_prefix,
            });
            let raise = tdz_throw_iife(ast, name, None);
            let else_branch = ast.add_expr(raise);
            ast.exprs[node.0 as usize] = Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            };
        }
    }
}
