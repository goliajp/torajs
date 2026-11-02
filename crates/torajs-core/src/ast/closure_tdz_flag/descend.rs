//! The statement lists nested in a statement, each flagged as a list
//! of its own.

use super::super::desugar_with::walk::arrow_nodes;
use super::super::switch_tdz_flag::flag_case_block;
use super::super::{Ast, Expr, ExprId, Param, StaticInit, Stmt};
use super::var_flag::declares_var;
use super::{flag_list, wrap};

/// Every statement list nested in `s`: blocks, function and class
/// bodies, and the bodies of the closures its own expressions write.
pub(super) fn descend(ast: &mut Ast, s: &mut Stmt, counter: &mut usize) {
    for a in arrow_nodes(ast, s) {
        flag_arrow(ast, a, counter);
    }
    match s {
        Stmt::Block(v) => flag_list(ast, v, counter),
        Stmt::FnDecl {
            body: v, params, ..
        } => flag_body(ast, params, v, counter),
        Stmt::Multi(v) => {
            for c in v.iter_mut() {
                descend(ast, c, counter);
            }
        }
        Stmt::Try {
            body,
            catch_body,
            finally_body,
            ..
        } => {
            flag_list(ast, body, counter);
            flag_list(ast, catch_body, counter);
            if let Some(f) = finally_body {
                flag_list(ast, f, counter);
            }
        }
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            descend(ast, then_branch, counter);
            if let Some(e) = else_branch {
                descend(ast, e, counter);
            }
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::Labeled { body, .. }
        | Stmt::ForOf { body, .. }
        | Stmt::ForOfSplitIter { body, .. } => descend(ast, body, counter),
        Stmt::For { init, body, .. } => {
            // the head's declarations are a list of their own: a closure
            // one of them makes may run before a later one has
            if let Some(i) = init {
                let mut head = vec![std::mem::replace(&mut **i, Stmt::Multi(Vec::new()))];
                flag_list(ast, &mut head, counter);
                **i = match head.len() {
                    1 => head.pop().expect("one head statement"),
                    _ => Stmt::Multi(head),
                };
            }
            descend(ast, body, counter);
        }
        Stmt::Switch {
            cases,
            default,
            default_at,
            ..
        } => {
            let heads = flag_case_block(ast, cases, default, *default_at, counter);
            for c in cases.iter_mut() {
                for b in c.body.iter_mut() {
                    descend(ast, b, counter);
                }
            }
            for b in default.iter_mut().flatten() {
                descend(ast, b, counter);
            }
            if !heads.is_empty() {
                wrap(s, |sw| heads.into_iter().chain([sw]).collect());
            }
        }
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => descend(ast, inner, counter),
        Stmt::ClassDecl {
            ctor,
            methods,
            static_methods,
            static_init,
            ..
        } => {
            if let Some(c) = ctor {
                flag_body(ast, &c.params, &mut c.body, counter);
            }
            for m in methods.iter_mut().chain(static_methods.iter_mut()) {
                flag_body(ast, &m.params, &mut m.body, counter);
            }
            for i in static_init.iter_mut() {
                match i {
                    StaticInit::Block(b) => flag_body(ast, &[], b, counter),
                    StaticInit::Field(f) => {
                        let mut e = Stmt::Expr(f.init);
                        descend(ast, &mut e, counter);
                    }
                }
            }
        }
        _ => {}
    }
}

/// A function body: a list of its own, and the scope of its `var`s.
fn flag_body(ast: &mut Ast, params: &[Param], body: &mut Vec<Stmt>, counter: &mut usize) {
    flag_list(ast, body, counter);
    if declares_var(body) {
        let bound = super::super::var_hoist::fn_bound_names(ast, params, body);
        super::var_flag::flag_vars(ast, body, &bound, counter);
    }
}

/// A closure's body is a list of its own, and a function scope whose
/// `var`s the hoist settles once the closure is lifted; it is lifted out
/// of the arena for the walk and put back.
fn flag_arrow(ast: &mut Ast, eid: ExprId, counter: &mut usize) {
    let Expr::ArrowFn { body, .. } = &mut ast.exprs[eid.0 as usize] else {
        return;
    };
    let mut body = std::mem::take(body);
    flag_list(ast, &mut body, counter);
    if declares_var(&body) {
        let Expr::ArrowFn { params, .. } = &ast.exprs[eid.0 as usize] else {
            unreachable!("flag_arrow: the node was an arrow a moment ago");
        };
        let params = params.clone();
        let bound = super::super::var_hoist::fn_bound_names(ast, &params, &body);
        super::var_flag::flag_vars(ast, &mut body, &bound, counter);
    }
    if let Expr::ArrowFn { body: slot, .. } = &mut ast.exprs[eid.0 as usize] {
        *slot = body;
    }
}
