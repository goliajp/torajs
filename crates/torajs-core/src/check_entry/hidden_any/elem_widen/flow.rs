//! Where a widened array goes, and the stores a check refuses that a
//! widening answers.
//!
//! A binding's array is one object whichever binding holds it, and
//! the lanes cannot convert it without copying it (a copy that a later
//! element store through either binding would no longer reach), so a
//! binding initialized or assigned from a widened one takes the same
//! element type ([`follow`]).
//!
//! A check that refuses the program may refuse a store a widening
//! makes legal: an array literal of another kind stored into an
//! unannotated binding ([`super::extend`]), `null` / `undefined`
//! pushed into a `T[]` binding (tsc reads a JS file without strict
//! null checks, where both belong to every type), or a `T[]` binding
//! handed to a `(T | null)[]` parameter, which an array admits by its
//! element type (§7.2 has no conversion either way). Each widens the
//! binding's declaration to `__nullable(T)[]` ([`refused`]).

use std::collections::{HashMap, HashSet};

use super::scope;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::Type;

/// The declarations by initializer: the written annotation of each.
fn decls(ast: &Ast) -> HashMap<ExprId, Option<&str>> {
    let mut out = HashMap::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::LetDecl { init, type_ann, .. } = s {
            out.insert(*init, type_ann.as_deref());
        }
        crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
    }
    out
}

/// The element of an annotation that spells an array of `number`,
/// `string` or `boolean`.
fn scalar_elem(ann: &str) -> Option<&str> {
    let el = (ann.strip_suffix("[]")).or_else(|| ann.strip_prefix("Array<")?.strip_suffix('>'))?;
    matches!(el, "number" | "string" | "boolean").then_some(el)
}

/// Whether the declaration annotated `ann` may take `wider`: an
/// unannotated one, or one written as the array `wider` widens.
fn admits(ann: Option<&str>, wider: &str) -> bool {
    let Some(ann) = ann else { return true };
    let Some(el) = scalar_elem(ann) else {
        return false;
    };
    wider == "any[]" || wider == format!("__nullable({el})[]")
}

/// Record `ann` for `init` unless it holds that one or a wider one;
/// true when it did.
pub(super) fn ask(asks: &mut HashMap<ExprId, String>, init: ExprId, ann: String) -> bool {
    let wider = match asks.get(&init) {
        None => true,
        Some(old) => ann == "any[]" && old != "any[]",
    };
    if wider {
        asks.insert(init, ann);
    }
    wider
}

/// Give every declaration a widened one flows into by name, whether as
/// its initializer or by a later store, the widened element type; true
/// when one was new or widened further.
pub(super) fn follow(ast: &Ast, asks: &mut HashMap<ExprId, String>) -> bool {
    if asks.is_empty() {
        return false;
    }
    let decls = decls(ast);
    let uses = scope::bindings(ast);
    // (the read of a widened binding, the declarations it flows into)
    let mut edges: Vec<(ExprId, Vec<ExprId>)> = Vec::new();
    for init in decls.keys() {
        if matches!(ast.get_expr(*init), Expr::Ident(_)) {
            edges.push((*init, vec![*init]));
        }
    }
    for e in &ast.exprs {
        if let Expr::Assign { target, value } = e
            && matches!(ast.get_expr(*value), Expr::Ident(_))
            && let Some(to) = uses.get(target)
        {
            edges.push((*value, to.iter().copied().collect()));
        }
    }
    let mut grew = false;
    let mut more = true;
    while more {
        more = false;
        for (read, to) in &edges {
            let from = uses.get(read).into_iter().flatten();
            let Some(ann) = from
                .filter_map(|d| asks.get(d))
                .max_by_key(|a| *a == "any[]")
            else {
                continue;
            };
            let ann = ann.clone();
            for d in to {
                if decls.get(d).is_some_and(|a| admits(*a, &ann)) && ask(asks, *d, ann.clone()) {
                    more = true;
                    grew = true;
                }
            }
        }
    }
    grew
}

/// The widenings that make a store of a refused check legal: `null` /
/// `undefined` pushed into a `T[]` binding, and a `T[]` binding passed
/// where `(T | null)[]` is declared. `types` are the refused round's.
pub(super) fn refused(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    asks: &mut HashMap<ExprId, String>,
) -> bool {
    let mut wants: Vec<(ExprId, Type)> = Vec::new();
    for e in &ast.exprs {
        let Expr::Call { callee, args } = e else {
            continue;
        };
        match ast.get_expr(*callee) {
            Expr::Member { obj, name } if name == "push" || name == "unshift" => {
                let Some(Type::Array(el)) = types.get(obj) else {
                    continue;
                };
                let nullish = |a: &ExprId| match types.get(a) {
                    Some(Type::Null | Type::Undefined) => true,
                    Some(Type::Nullable(t)) => **t == **el,
                    _ => false,
                };
                if args.iter().any(nullish) {
                    wants.push((*obj, (**el).clone()));
                }
            }
            _ => {
                let Some(Type::Function(params, _)) = types.get(callee) else {
                    continue;
                };
                for (a, p) in args.iter().zip(params) {
                    if let (Some(Type::Array(el)), Type::Array(pel)) = (types.get(a), p)
                        && matches!(&**pel, Type::Nullable(t) if **t == **el)
                    {
                        wants.push((*a, (**el).clone()));
                    }
                }
            }
        }
    }
    wants.retain(|(_, el)| matches!(el, Type::Number | Type::String | Type::Boolean));
    if wants.is_empty() {
        return false;
    }
    let decls = decls(ast);
    let uses = scope::bindings(ast);
    let mut grew = false;
    let mut seen: HashSet<ExprId> = HashSet::new();
    for (read, el) in wants {
        let ann = crate::check_type_to_ann::type_to_value_ann(&Type::Array(Box::new(
            Type::Nullable(Box::new(el)),
        )));
        for d in uses.get(&read).into_iter().flatten() {
            if seen.insert(*d) && decls.get(d).is_some_and(|a| admits(*a, &ann)) {
                grew |= ask(asks, *d, ann.clone());
            }
        }
    }
    grew
}
