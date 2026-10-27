//! The bodies an instance method call can run, split out of
//! [`super`].

use std::collections::HashMap;

use crate::ast::{Ast, ExprId, Stmt};
use crate::check::Type;

/// Every body a call of instance method `key` on `recv` can run: the
/// one the receiver's class resolves (its own or the nearest
/// ancestor's), and each override in a class derived from it — the
/// receiver may be an instance of any of them.
pub(crate) fn class_method_decls(
    types: &HashMap<ExprId, Type>,
    ast: &Ast,
    recv: ExprId,
    key: &str,
) -> Vec<String> {
    let Some(cname) = types
        .get(&recv)
        .and_then(|t| crate::check_type_of_member_accessor::class_name_of(t, ast))
    else {
        return Vec::new();
    };
    let has = |c: &str| {
        let body = format!("__cm_{c}__{key}");
        ast.stmts
            .iter()
            .any(|s| matches!(s, Stmt::FnDecl { name, .. } if *name == body))
            .then_some(body)
    };
    let mut out: Vec<String> = Vec::new();
    let mut up = Some(cname.clone());
    while let Some(c) = up {
        if let Some(b) = has(&c) {
            out.push(b);
            break;
        }
        up = ast.class_parents.get(&c).cloned().flatten();
    }
    let descends = |c: &String| {
        let mut c = c;
        while let Some(Some(p)) = ast.class_parents.get(c) {
            if *p == cname {
                return true;
            }
            c = p;
        }
        false
    };
    out.extend(
        ast.class_parents
            .keys()
            .filter(|c| descends(c))
            .filter_map(|c| has(c)),
    );
    out
}

/// Is `e`, past any `as` wrapping, a class method read off its receiver
/// as a value (`c.t`)? Whatever face its type spells, the value is the
/// prototype's method cell, and only its boxed entry supplies the
/// receiver and the defaults.
pub(crate) fn is_method_value(types: &HashMap<ExprId, Type>, ast: &Ast, mut e: ExprId) -> bool {
    while let crate::ast::Expr::As { expr, .. } = ast.get_expr(e) {
        e = *expr;
    }
    let crate::ast::Expr::Member { obj, name } = ast.get_expr(e) else {
        return false;
    };
    !class_method_decls(types, ast, *obj, name).is_empty()
}

/// Is `e` a method value, or a choice (`?:`, `??`) one of whose arms,
/// at any depth, is one?
pub(crate) fn has_method_value_arm(types: &HashMap<ExprId, Type>, ast: &Ast, e: ExprId) -> bool {
    match ast.get_expr(e) {
        &crate::ast::Expr::Ternary {
            then_branch: a,
            else_branch: b,
            ..
        }
        | &crate::ast::Expr::Nullish { lhs: a, rhs: b } => {
            has_method_value_arm(types, ast, a) || has_method_value_arm(types, ast, b)
        }
        _ => is_method_value(types, ast, e),
    }
}
