//! Contextual typing a declared target hands an arrow written into it
//! by assignment or by `return` (split from infer_closure_lets.rs when
//! it passed the 400-line mark): the arrow's unannotated params take
//! the target's fn type.

use super::infer_closure_lets::{array_elem_ann, field_ann_of, lifted_closure_name};
use super::infer_closure_params::{AnnScopes, Anns};
use super::{Ast, Expr, ExprId, Stmt};

/// The assignment counterpart: writing an arrow into an already-typed
/// place types it, the same way initializing that place does.
///
/// A binding, a field and an element all say what they hold, and only
/// the declaration position was reading it — so the second line of
///
///     let g: (n: number) => number = (n) => n;
///     g = (n) => n + 1;
///
/// left the arrow contextless while the call still dispatched through
/// the declared signature, and `g(3)` SIGSEGVed. `fs[0] = cb` on a
/// declared array answered -562949953421311 and `o.f = cb` on a
/// declared field crashed the same way the rebind did.
///
/// Walks the expression arena rather than the statement tree: an
/// assignment is an expression and can sit anywhere one can, and this
/// question does not care where.
pub(super) fn seed_assign_hints(
    ast: &Ast,
    anns: &AnnScopes,
    closure_hints: &mut std::collections::HashMap<String, String>,
) {
    for (i, e) in ast.exprs.iter().enumerate() {
        let Expr::Assign { target, value } = e else {
            continue;
        };
        let Some(fn_name) = lifted_closure_name(ast, *value) else {
            continue;
        };
        // `__this` is not a program-wide name — see
        // [`seed_this_assign_hints`], which answers for it per function.
        if super::infer_closure_this_scope::is_this_rooted(ast, *target) {
            continue;
        }
        if let Some(ann) = assign_target_ann(ast, *target, anns.at(ast, ExprId(i as u32))) {
            closure_hints.insert(fn_name, ann);
        }
    }
}

/// What an assignment target says it holds: a binding's own
/// annotation, a field's declared type, or an array's element type.
fn assign_target_ann(ast: &Ast, target: ExprId, all_anns: Anns<'_>) -> Option<String> {
    match ast.get_expr(target) {
        Expr::Ident(n) => all_anns.get(n).cloned(),
        Expr::Member { obj, name } => {
            let obj_ann =
                super::infer_closure_params::resolve_receiver_ann(ast, *obj, all_anns, None)?;
            field_ann_of(ast, &obj_ann, name)
        }
        Expr::Index { obj, .. } => {
            let obj_ann =
                super::infer_closure_params::resolve_receiver_ann(ast, *obj, all_anns, None)?;
            array_elem_ann(&obj_ann).map(str::to_string)
        }
        _ => None,
    }
}

/// The `return` counterpart of the container walk: a fn whose declared
/// return type is a fn type contextually types an arrow it returns.
///
/// `function make(): (n: number) => number { return (n) => n + 1 }` —
/// the arrow is written with no annotation of its own, and without
/// this it takes the same contextless `string` default that a field
/// or an element used to, so `make()(3)` answered 3.
///
/// Nested `FnDecl` bodies are not descended into: their returns
/// belong to their own declared type, and each is reached by the
/// caller's own walk over `ast.stmts`.
pub(super) fn seed_return_hints(
    ast: &Ast,
    body: &[Stmt],
    ret_ann: &str,
    closure_hints: &mut std::collections::HashMap<String, String>,
) {
    for s in body {
        match s {
            Stmt::Return(Some(e)) => {
                if let Some(fn_name) = lifted_closure_name(ast, *e) {
                    closure_hints.insert(fn_name, ret_ann.to_string());
                }
            }
            Stmt::FnDecl { .. } => {}
            _ => crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |list| {
                seed_return_hints(ast, list, ret_ann, closure_hints)
            }),
        }
    }
}

/// A lifted closure a hint types hands the hint's return on to the
/// arrows it returns in turn: `function mk(): () => F { return () =>
/// (x) => x + 1 }` types the inner `x` from `F`, one level per round.
pub(super) fn chain_return_hints(
    ast: &Ast,
    mut closure_hints: std::collections::HashMap<String, String>,
) -> std::collections::HashMap<String, String> {
    let bodies: std::collections::HashMap<&str, &[Stmt]> = (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::FnDecl {
                name,
                body,
                return_type: None,
                ..
            } => Some((name.as_str(), body.as_slice())),
            _ => None,
        })
        .collect();
    let mut work: Vec<String> = closure_hints.keys().cloned().collect();
    while let Some(f) = work.pop() {
        let Some(body) = bodies.get(f.as_str()) else {
            continue;
        };
        let hint = &closure_hints[&f];
        let Some((_, ret)) = super::infer_closure_params_helpers::project_fn_type_ann(ast, hint)
        else {
            continue;
        };
        let mut inner = std::collections::HashMap::new();
        seed_return_hints(ast, body, &ret, &mut inner);
        for (g, ann) in inner {
            if !closure_hints.contains_key(&g) {
                closure_hints.insert(g.clone(), ann);
                work.push(g);
            }
        }
    }
    closure_hints
}
