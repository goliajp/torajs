//! The member reads a class method can be reached through: a class
//! method entry the desugar calls by name is every use of the method
//! only while nothing reads its name as a member.

use std::collections::HashSet;

use super::super::super::push_child_stmts;
use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, Stmt};

/// The method name of a plain class method entry `__cm_<C>__<m>`, when
/// the name splits one way only.
pub(super) fn method_of(f: &str) -> Option<&str> {
    let rest = f
        .strip_prefix("__cm_")
        .filter(|_| !f.starts_with("__cm_gen_"))?;
    match rest.split("__").collect::<Vec<_>>()[..] {
        [c, m] if !c.is_empty() && !m.is_empty() => Some(m),
        _ => None,
    }
}

/// Every property name a member expression the program holds reads,
/// and the method of every `this.m()` call the class desugar rewrote by
/// name (a twin body may restore its member shape).
pub(super) fn member_names(ast: &Ast) -> HashSet<String> {
    let mut roots: Vec<ExprId> = Vec::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        visit_stmt_exprs(s, &mut |e| roots.push(e));
        if let Stmt::FnDecl { params, .. } = s {
            roots.extend(params.iter().filter_map(|p| p.default));
        }
        push_child_stmts(s, &mut stack);
    }
    roots.extend(ast.cm_this_static_calls.values().copied());
    let mut seen: HashSet<ExprId> = HashSet::new();
    let mut names = HashSet::new();
    while let Some(e) = roots.pop() {
        if !seen.insert(e) {
            continue;
        }
        if let Expr::Member { name, .. } = ast.get_expr(e) {
            names.insert(name.clone());
        }
        visit_expr_children(ast, e, &mut |c| roots.push(c));
    }
    names
}
