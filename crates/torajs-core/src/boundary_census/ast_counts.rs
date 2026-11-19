//! The census counts read off the checked AST rather than noted by the
//! lowering:
//!
//! - `AS`: each `v as T` whose operand the checker typed `any` and whose
//!   target is not `any` / `unknown`, by target kind and by where the
//!   assertion's value goes (`let` init, `return`, call argument, or
//!   used in place);
//! - `DP`: one line when the program can turn a declared field into an
//!   accessor, saying whether only literal keys can (`literal-key`) or
//!   any name can (`dynamic-key`).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::ast::desugar_with::walk::{expr_children, stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::Type;

/// (row, function, site, kind, count)
pub(super) type Count = (&'static str, String, Option<ExprId>, String, u64);

/// Each expression's parent, the first in arena order where a node is
/// shared.
pub(super) fn parents(ast: &Ast) -> Vec<Option<ExprId>> {
    let mut out = vec![None; ast.exprs.len()];
    for i in 0..ast.exprs.len() {
        let parent = ExprId(i as u32);
        for c in expr_children(ast, parent) {
            if let Some(slot @ None) = out.get_mut(c.0 as usize) {
                *slot = Some(parent);
            }
        }
    }
    out
}

pub(super) fn counts(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    parents: &[Option<ExprId>],
) -> Vec<Count> {
    let twins = crate::ast::twin_body_exprs(ast);
    let mut found: BTreeMap<(String, u32, String), u64> = BTreeMap::new();
    let mut each_fn = |func: &str, body: &[Stmt]| {
        crate::ast::walk_stmts(body, &mut |s| {
            let use_of_root = match s {
                Stmt::LetDecl { .. } => "let",
                Stmt::Return(_) => "return",
                _ => "direct",
            };
            for root in stmt_exprs(s) {
                let mut stack = vec![root];
                let mut seen = HashSet::new();
                while let Some(e) = stack.pop() {
                    if !seen.insert(e) || twins.contains(&e) {
                        continue;
                    }
                    if let Some(kind) = asserted_kind(ast, types, e) {
                        let used = if e == root {
                            use_of_root
                        } else {
                            use_in_parent(ast, parents, e)
                        };
                        *found
                            .entry((func.to_string(), e.0, format!("{kind}/{used}")))
                            .or_default() += 1;
                    }
                    stack.extend(expr_children(ast, e));
                }
            }
        });
    };
    for s in &ast.stmts {
        match s {
            Stmt::FnDecl { name, body, .. } => each_fn(name, body),
            other => each_fn("main", std::slice::from_ref(other)),
        }
    }
    let mut out: Vec<Count> = (found.into_iter())
        .map(|((func, e, kind), n)| ("AS", func, Some(ExprId(e)), kind, n))
        .collect();
    let names = &ast.accessor_field_names;
    if names.reaches_every_name() {
        out.push(("DP", "-".into(), None, "dynamic-key".into(), 1));
    } else if names.reaches_any() {
        out.push(("DP", "-".into(), None, "literal-key".into(), 1));
    }
    out
}

/// The target kind of `e` when it is an assertion of an `any` operand
/// to a type that is not `any`.
fn asserted_kind(ast: &Ast, types: &HashMap<ExprId, Type>, e: ExprId) -> Option<&'static str> {
    let Expr::As { expr, ty_ann } = ast.get_expr(e) else {
        return None;
    };
    if !matches!(types.get(expr), Some(Type::Any)) {
        return None;
    }
    let t = crate::ast::type_ann::nullish::strip_nullish(ty_ann).trim();
    Some(match t {
        "any" | "unknown" | "__nonnull__" | "const" => return None,
        "number" | "string" | "boolean" | "bigint" => "scalar",
        _ if t.ends_with("[]") || t.starts_with("Array<") || t.starts_with("ReadonlyArray<") => {
            "array"
        }
        _ if t.contains("=>") || t == "Function" => "function",
        _ if t.starts_with('{') || t.starts_with("__inlobj(") => "object-literal",
        _ if ast.class_parents.contains_key(t) => "class",
        _ => "interface-or-other",
    })
}

fn use_in_parent(ast: &Ast, parents: &[Option<ExprId>], e: ExprId) -> &'static str {
    let Some(p) = parents.get(e.0 as usize).copied().flatten() else {
        return "direct";
    };
    match ast.get_expr(p) {
        Expr::Call { args, .. } | Expr::New { args, .. } if args.contains(&e) => "arg",
        _ => "direct",
    }
}
