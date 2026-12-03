//! The default-value round of [`crate::ast_closure_param_tag`]'s
//! fixpoint.

use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::ast_closure_param_tag::decl_table::{DeclId, Site};
use crate::ast_closure_param_tag::{Held, is_closure_shaped, push_child_stmts};
use std::collections::{HashMap, HashSet};

/// r359 — a fn-typed param whose DEFAULT is closure-shaped receives
/// the cell through the call-site pad (`h2()` → `h2(a)`,
/// apply_default_args — which runs later in the pipeline), so the
/// argument round never sees it: the param kept __fn( and the padded
/// cell was dispatched as a raw code address (EXIT=138). A param its
/// own body assigns a closure-shaped value to holds the cell the same
/// way (`if (d === undefined) d = () => 2`, the guard a default moved
/// into the body becomes): the slot refused the store (`slot is
/// FnSig but value is Closure`). One round of
/// [`crate::ast_closure_param_tag::tag_closure_arg_params`]'s
/// fixpoint; true when it marked a param.
pub(crate) fn mark_closure_defaults(
    ast: &Ast,
    fn_params: &HashMap<String, Vec<(usize, String)>>,
    held: Held,
    ret_marked: &HashSet<String>,
    marked: &mut HashSet<(String, usize)>,
) -> bool {
    let shaped = |e| is_closure_shaped(ast, e, held, ret_marked);
    let mut changed = false;
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::FnDecl {
            name, params, body, ..
        } = s
            && let Some(fps) = fn_params.get(name)
        {
            for (idx, _) in fps {
                if marked.contains(&(name.clone(), *idx)) {
                    continue;
                }
                let by_default = params.get(*idx).and_then(|p| p.default).is_some_and(shaped);
                let param = held.1.at(&Site::Param(name.clone(), *idx));
                let assigned =
                    || param.is_some_and(|p| assigns_closure(ast, held, body, p, &shaped));
                if (by_default || assigned()) && marked.insert((name.clone(), *idx)) {
                    changed = true;
                }
            }
        }
        push_child_stmts(s, &mut stack);
    }
    changed
}

/// Does the body (its own frame) assign the parameter `param` a
/// closure-shaped value? A block's own binding of the same name is
/// another declaration.
fn assigns_closure(
    ast: &Ast,
    (_, scopes): Held,
    body: &[Stmt],
    param: DeclId,
    shaped: &impl Fn(ExprId) -> bool,
) -> bool {
    let mut hit = false;
    let mut visit = |e: ExprId| {
        let mut work = vec![e];
        while let Some(e) = work.pop() {
            if let Expr::Assign { target, value } = ast.get_expr(e)
                && matches!(ast.get_expr(*target), Expr::Ident(_) | Expr::UndefSlot(_))
                && scopes.decls_of(*target).any(|d| d == param)
                && shaped(*value)
            {
                hit = true;
            }
            visit_expr_children(ast, e, &mut |c| work.push(c));
        }
    };
    for s in body {
        visit_stmt_exprs(s, &mut visit);
    }
    hit
}
