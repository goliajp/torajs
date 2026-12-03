//! Which names may reach a cell through another name: a value handed
//! on (`f(xs)`, `let y = xs`, `xs.sort()`'s answer) is the same cell
//! under a name the scan cannot follow.

use crate::ast::{Ast, Expr, ExprId, Stmt};
use std::collections::HashSet;

/// Methods that answer their receiver: a use of their result is an
/// alias of the source.
const SELF_RETURNING: [&str; 4] = ["sort", "reverse", "fill", "copyWithin"];

/// Adds to `escaping` every name whose value is handed on: an
/// identifier not in `based` (the expressions only read as a base, a
/// callee or an assignment target), and the receiving side of a
/// binding or assignment that may hold an existing cell.
pub(super) fn note_escaping(ast: &Ast, based: &HashSet<u32>, escaping: &mut HashSet<String>) {
    for (i, e) in ast.exprs.iter().enumerate() {
        if let Expr::Ident(n) = e
            && !based.contains(&(i as u32))
        {
            escaping.insert(n.clone());
        }
        // the receiving side of a handed-on value is the same cell
        // under another name: `const d = c; d.forEach(cb)` with cb
        // shortening `c`
        if let Expr::Assign { target, value } = e
            && let Expr::Ident(n) = ast.get_expr(*target)
            && may_be_existing_cell(ast, *value)
        {
            escaping.insert(n.clone());
        }
    }
    note_alias_bindings(ast, &ast.stmts.iter().collect::<Vec<_>>(), escaping);
}

/// False only for an initializer that builds a new value, which no
/// other name can reach yet.
fn may_be_existing_cell(ast: &Ast, e: ExprId) -> bool {
    !matches!(
        ast.get_expr(e),
        Expr::Array(_)
            | Expr::ObjectLit { .. }
            | Expr::Number(_)
            | Expr::String(_)
            | Expr::Bool(_)
            | Expr::Null
    )
}

fn note_alias_bindings(ast: &Ast, stmts: &[&Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        if let Stmt::LetDecl { name, init, .. } = s
            && may_be_existing_cell(ast, *init)
        {
            out.insert(name.clone());
        }
        if let Stmt::FnDecl { body, .. } = s {
            note_alias_bindings(ast, &body.iter().collect::<Vec<_>>(), out);
        }
        note_alias_bindings(
            ast,
            &crate::ast::desugar_with::walk::stmt_children_ref(s),
            out,
        );
    }
}

pub(super) fn note_non_escaping_children(ast: &Ast, e: &Expr, based: &mut HashSet<u32>) {
    match e {
        Expr::Member { obj, name } if !SELF_RETURNING.contains(&name.as_str()) => {
            based.insert(obj.0);
        }
        Expr::Index { obj, .. } => {
            based.insert(obj.0);
        }
        Expr::Call { callee, .. } => {
            based.insert(callee.0);
        }
        Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => {
            if matches!(ast.get_expr(*target), Expr::Ident(_) | Expr::UndefSlot(_)) {
                based.insert(target.0);
            }
        }
        _ => {}
    }
}
