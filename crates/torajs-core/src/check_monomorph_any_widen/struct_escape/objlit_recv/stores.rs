//! What the body of an object literal's method stores into outer
//! bindings off its receiver, which decides whether its twin can widen
//! every slot ([`super`]).

use std::collections::HashSet;

use crate::ast::desugar_with::walk::{expr_children, stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, Stmt, walk_stmts};
use crate::check::Type;

/// The stores into a binding among `outer` the body of `name` makes of
/// a value read off its receiver: `__this`, or a local of its own
/// holding one. A closure capturing such a name counts as reading it.
/// Every binding the body introduces counts: a for-of variable holds
/// what its element expression reads, a `using` what its initializer
/// reads, and a caught value may be anything. A body that builds a
/// closure answers every store into `outer` (the closure's own writes to
/// the body's locals are not walked here, so any local may hold such a
/// value), and `None` when one of its closures stores into `outer`
/// itself.
pub(super) fn receiver_stores(
    ast: &Ast,
    name: &str,
    outer: &[String],
) -> Option<Vec<(String, ExprId)>> {
    let body = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl { name: n, body, .. } if n == name => Some(body),
        _ => None,
    })?;
    let mut stores: Vec<(String, ExprId)> = Vec::new();
    let mut tainted: HashSet<String> = HashSet::from(["__this".to_string()]);
    let mut closures: Vec<String> = Vec::new();
    walk_stmts(body, &mut |s| {
        match s {
            Stmt::LetDecl { name, init, .. } | Stmt::UsingDecl { name, init, .. } => {
                stores.push((name.clone(), *init))
            }
            Stmt::ForOf {
                var_name,
                elem_expr,
                ..
            } => stores.push((var_name.clone(), *elem_expr)),
            Stmt::ForOfSplitIter {
                var_name, parent, ..
            } => stores.push((var_name.clone(), *parent)),
            Stmt::Try {
                catch_param: Some(p),
                ..
            } => {
                tainted.insert(p.clone());
            }
            _ => {}
        }
        for e in stmt_exprs(s) {
            closures_in(ast, e, &mut closures);
            assigns_in(ast, e, &mut stores);
        }
    });
    if !closures.is_empty() {
        if closures_write(ast, closures, outer) {
            return None;
        }
        stores.retain(|(n, _)| outer.contains(n));
        return Some(stores);
    }
    loop {
        let before = tainted.len();
        for (n, v) in &stores {
            if reads_any(ast, *v, &tainted) {
                tainted.insert(n.clone());
            }
        }
        if tainted.len() == before {
            break;
        }
    }
    Some(
        (stores.into_iter())
            .filter(|(n, v)| outer.contains(n) && reads_any(ast, *v, &tainted))
            .collect(),
    )
}

/// Does a store of `e` keep the twin: an array literal, or what a call
/// or `new` answers?
pub(super) fn twin_store(ast: &Ast, e: ExprId) -> bool {
    match ast.get_expr(e) {
        Expr::Array(_)
        | Expr::Call { .. }
        | Expr::New { .. }
        | Expr::NewDynamic { .. }
        | Expr::OptCall { .. } => true,
        Expr::As { expr: e, .. } | Expr::Sequence { right: e, .. } => twin_store(ast, *e),
        _ => false,
    }
}

/// An array of numbers, strings or booleans: the binding types whose
/// assignment decode-copies an `any` value into a fresh block.
pub(super) fn scalar_array(ty: &Type) -> bool {
    matches!(ty, Type::Array(e) if matches!(**e, Type::Number | Type::String | Type::Boolean))
}

/// Every `name = value` (plain or compound) under expression `e`.
fn assigns_in(ast: &Ast, e: ExprId, out: &mut Vec<(String, ExprId)>) {
    if let Expr::Assign { target, value } = ast.get_expr(e)
        && let Expr::Ident(n) = ast.get_expr(*target)
    {
        out.push((n.clone(), *value));
    }
    for c in expr_children(ast, e) {
        assigns_in(ast, c, out);
    }
}

/// The lifted closures built under expression `e`.
fn closures_in(ast: &Ast, e: ExprId, out: &mut Vec<String>) {
    if let Expr::Closure { fn_name, .. } = ast.get_expr(e) {
        out.push(fn_name.clone());
    }
    for c in expr_children(ast, e) {
        closures_in(ast, c, out);
    }
}

/// Does one of the lifted closures `names`, or one they build, store
/// into a binding among `outer`?
fn closures_write(ast: &Ast, mut names: Vec<String>, outer: &[String]) -> bool {
    let mut seen: HashSet<String> = HashSet::new();
    while let Some(n) = names.pop() {
        if !seen.insert(n.clone()) {
            continue;
        }
        for s in &ast.stmts {
            let Stmt::FnDecl { name, body, .. } = s else {
                continue;
            };
            if *name != n {
                continue;
            }
            let writes = crate::ast::free_vars_write::outer_writes(ast, s);
            if writes.iter().any(|w| outer.contains(w)) {
                return true;
            }
            walk_stmts(body, &mut |st| {
                for e in stmt_exprs(st) {
                    closures_in(ast, e, &mut names);
                }
            });
        }
    }
    false
}

/// Does expression `e` read one of `names`?
fn reads_any(ast: &Ast, e: ExprId, names: &HashSet<String>) -> bool {
    let here = match ast.get_expr(e) {
        Expr::Ident(n) => names.contains(n),
        Expr::Closure { captures, .. } => captures.iter().any(|c| names.contains(c)),
        _ => false,
    };
    here || expr_children(ast, e)
        .into_iter()
        .any(|c| reads_any(ast, c, names))
}
