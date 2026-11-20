//! The rewrite half of the closure TDZ flag — what each collected
//! [`Site`] becomes — split out of the parent under the file-size line.

use crate::ast::clone_body::BodyCloner;
use crate::ast::dflt_param_tdz::tdz_throw_iife;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId};

/// One occurrence of the binding's name inside code that may run
/// before its declaration.
pub(in crate::ast) enum Site {
    Read(ExprId),
    Write {
        assign: ExprId,
        value: ExprId,
    },
    Incr {
        node: ExprId,
        is_inc: bool,
        is_prefix: bool,
    },
}

/// A [`Site`], or a node that reads the name first and whose shape a
/// later pass keys on, which the class flag (`class_flag`) guards.
pub(in crate::ast) enum Step {
    Site(Site),
    /// `new C()`, `C.m(…)`, `C.x = v`: the guard goes ahead of the
    /// whole node, which keeps its shape.
    Wrap(ExprId),
    /// `operand instanceof C`: the operand is evaluated before the
    /// name is read (§13.10.1), so the guard's dead arm evaluates a
    /// copy of it, and the live node keeps its bare right-hand side.
    InstanceOf {
        node: ExprId,
        operand: ExprId,
    },
}

/// `flag ? undefined : <raise>` — the guard every site's rewrite
/// hangs off; its own value is never used. `before` is evaluated ahead
/// of the raise.
fn guard(ast: &mut Ast, name: &str, flag: &str, before: Option<ExprId>) -> ExprId {
    let cond = ast.add_expr(Expr::Ident(flag.to_string()));
    let then_branch = ast.add_expr(Expr::Ident("undefined".to_string()));
    let else_branch = dead_arm(ast, name, before);
    ast.add_expr(Expr::Ternary {
        cond,
        then_branch,
        else_branch,
    })
}

/// The arm taken in the dead zone: `before` (when there is one), then
/// the raise. `before` stays in the arm's own scope, so an `await` or a
/// `yield` in it suspends the function it was written in. The raise
/// completes abruptly, so it is typed `never` and the arm adds nothing
/// to the type of the conditional it ends.
fn dead_arm(ast: &mut Ast, name: &str, before: Option<ExprId>) -> ExprId {
    let raise = tdz_throw_iife(ast, name, None, kw::NEVER);
    let raise = ast.add_expr(raise);
    match before {
        Some(left) => ast.add_expr(Expr::Sequence { left, right: raise }),
        None => raise,
    }
}

/// `(<guard>, node)` in place of `node`, which moves to a new id with
/// the side-table entries keyed by its old one.
fn guard_ahead(ast: &mut Ast, node: ExprId, name: &str, flag: &str, before: Option<ExprId>) {
    let moved = ast.add_expr(ast.exprs[node.0 as usize].clone());
    ast.expr_spans[moved.0 as usize] = ast.expr_spans[node.0 as usize];
    let mut cloner = BodyCloner::new(ast);
    cloner.map.insert(node, moved);
    crate::ast::clone_body_tables::migrate(&mut cloner);
    let left = guard(ast, name, flag, before);
    ast.exprs[node.0 as usize] = Expr::Sequence { left, right: moved };
}

/// Every site of one binding, `sites` in walk order.
pub(in crate::ast) fn rewrite_sites(ast: &mut Ast, sites: Vec<Site>, name: &str, flag: &str) {
    rewrite_steps(ast, sites.into_iter().map(Step::Site).collect(), name, flag);
}

/// Every step of one binding, in walk order. A write's or an
/// instanceof's dead arm evaluates a copy of an operand, so the steps
/// inside it are rewritten before the copy is made: the reads, updates
/// and wraps first, then the copying steps innermost first.
pub(in crate::ast) fn rewrite_steps(ast: &mut Ast, steps: Vec<Step>, name: &str, flag: &str) {
    let (writes, rest): (Vec<Step>, Vec<Step>) = steps
        .into_iter()
        .partition(|s| matches!(s, Step::Site(Site::Write { .. }) | Step::InstanceOf { .. }));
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
fn dead_copy(ast: &mut Ast, value: ExprId, done: &[(ExprId, ExprId)]) -> ExprId {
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
    site: Step,
    name: &str,
    flag: &str,
    done: &mut Vec<(ExprId, ExprId)>,
) {
    match site {
        Step::Site(Site::Read(eid)) => {
            let left = guard(ast, name, flag, None);
            let right = ast.add_expr(Expr::Ident(name.to_string()));
            ast.exprs[eid.0 as usize] = Expr::Sequence { left, right };
        }
        Step::Site(Site::Write { assign, value }) => {
            // `flag ? (x = v) : (v, raise)` — the right-hand side is
            // evaluated on both arms (§13.15.2 step 1.d precedes the
            // PutValue of step 1.e that throws), the dead arm on its own copy.
            let cond = ast.add_expr(Expr::Ident(flag.to_string()));
            let target = ast.add_expr(Expr::Ident(name.to_string()));
            let then_branch = ast.add_expr(Expr::Assign { target, value });
            let copy = dead_copy(ast, value, done);
            let else_branch = dead_arm(ast, name, Some(copy));
            ast.exprs[assign.0 as usize] = Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            };
            done.push((assign, then_branch));
        }
        Step::Wrap(node) => guard_ahead(ast, node, name, flag, None),
        Step::InstanceOf { node, operand } => {
            let copy = dead_copy(ast, operand, done);
            guard_ahead(ast, node, name, flag, Some(copy));
        }
        Step::Site(Site::Incr {
            node,
            is_inc,
            is_prefix,
        }) => {
            let cond = ast.add_expr(Expr::Ident(flag.to_string()));
            let target = ast.add_expr(Expr::Ident(name.to_string()));
            let then_branch = ast.add_expr(Expr::PostIncr {
                target,
                is_inc,
                is_prefix,
            });
            let else_branch = dead_arm(ast, name, None);
            ast.exprs[node.0 as usize] = Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            };
        }
    }
}
