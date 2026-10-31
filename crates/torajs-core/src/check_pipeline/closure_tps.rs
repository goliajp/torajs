//! The type parameters a lifted closure's annotations may name.
//!
//! An arrow written inside a generic body (`(x: T) => ...` in
//! `function w<T>` or a method of `class G<T>`) is lifted to a top-level
//! declaration that has no type parameters of its own, yet spells the
//! enclosing ones. Each specialization clones it with its type
//! arguments substituted (`check_monomorph_closures`); the original's
//! signature names them as type variables, as its constructing body does.

use std::collections::HashMap;

use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, Stmt};

/// The type parameters `name`'s signature is spelled in: its own, or,
/// for a lifted closure some generic body constructs, that body's,
/// which shadow a same-named alias outside it (`type T = string`).
/// `cache` holds [`closure_type_params`], computed on first need.
pub(super) fn of<'a>(
    ast: &Ast,
    cache: &'a mut Option<HashMap<String, Vec<String>>>,
    (is_closure, name): (bool, &str),
    own: &'a [String],
) -> &'a [String] {
    if !is_closure {
        return own;
    }
    let tps = cache.get_or_insert_with(|| closure_type_params(ast));
    tps.get(name).map_or(own, Vec::as_slice)
}

/// For every lifted closure some generic declaration constructs,
/// directly or through closures it constructs, that declaration's
/// type parameters.
pub(super) fn closure_type_params(ast: &Ast) -> HashMap<String, Vec<String>> {
    let mut bodies: HashMap<&str, &[Stmt]> = HashMap::new();
    let mut generic: Vec<(&str, &Vec<String>)> = Vec::new();
    for s in &ast.stmts {
        if let Stmt::FnDecl {
            name,
            type_params,
            body,
            ..
        } = s
        {
            bodies.insert(name, body);
            if !type_params.is_empty() {
                generic.push((name, type_params));
            }
        }
    }
    // only the bodies a generic declaration reaches are walked, each
    // once: a program without generics walks none
    let mut constructs: HashMap<&str, Vec<String>> = HashMap::new();
    let mut tps: HashMap<String, Vec<String>> = HashMap::new();
    for (decl, params) in generic {
        let mut stack: Vec<&str> = vec![decl];
        while let Some(d) = stack.pop() {
            let made = constructs.entry(d).or_insert_with(|| {
                let mut out = Vec::new();
                for st in bodies.get(d).copied().unwrap_or_default() {
                    visit_stmt_exprs(st, &mut |e| closures_in(ast, e, &mut out));
                }
                out
            });
            for c in made.iter() {
                let seen = tps.entry(c.clone()).or_default();
                let fresh: Vec<&String> = params.iter().filter(|p| !seen.contains(p)).collect();
                if fresh.is_empty() {
                    continue;
                }
                seen.extend(fresh.into_iter().cloned());
                if let Some((k, _)) = bodies.get_key_value(c.as_str()) {
                    stack.push(*k);
                }
            }
        }
    }
    tps
}

fn closures_in(ast: &Ast, e: ExprId, out: &mut Vec<String>) {
    if let Expr::Closure { fn_name, .. } = ast.get_expr(e) {
        out.push(fn_name.clone());
    }
    visit_expr_children(ast, e, &mut |c| closures_in(ast, c, out));
}
