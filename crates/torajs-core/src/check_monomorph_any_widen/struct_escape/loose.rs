//! Which lifted closures may be called other than through their
//! typed face, and so take an all-`any` twin ([`super::closure`]). These
//! construction sites are only ever called through a typed face the
//! checker holds to the closure's own parameter types:
//! - the callee of its own call, but for one whose argument list keeps
//!   a dynamic `...spread`: that call runs through the runtime spread
//!   kernel, which hands the value every argument through `any`;
//! - the init of a binding whose declared parameter types are the
//!   closure's and whose every reference is a call's callee;
//! - the callback of a typed array's `map` / `filter` / `reduce` /
//!   `reduceRight` / `forEach` / `find*` / `some` / `every`, which the
//!   lowering calls directly (`ssa_lower_call_arr_ho`,
//!   `ssa_lower_call_arr_predicate`; an `arguments`-reading callback
//!   has an argv face and no twin anyway);
//! - the comparator of a typed array's `sort` taking the element type:
//!   both sort lanes hand it only elements of that kind (`sort_holes`);
//! - the callback of `s.replace(re, cb)` on a string whose signature
//!   the kernel lane serves through the typed callback ABI
//!   (`ssa_lower_call_str_regex_emit::callback_stays_typed`, the same
//!   predicate that lane decides by); the view lane calls a view twin.

use std::collections::{HashMap, HashSet};

use super::is_twin;
use super::typed_sites::typed_callback_sites;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::{Checker, Type};

/// The lifted closures, in arena order, with a construction site whose
/// value may be called other than through its typed face.
pub(super) fn loose_closures(c: &Checker, ast: &Ast) -> Vec<String> {
    loose_values(c, ast, "__closure_")
}

/// [`loose_closures`] over the lifted bodies named `prefix…`.
pub(in crate::check_monomorph_any_widen) fn loose_values(
    c: &Checker,
    ast: &Ast,
    prefix: &str,
) -> Vec<String> {
    let callees = typed_callees(ast);
    // names read anywhere other than as a callee, and names a typed call
    // hands an `any` argument for an object parameter, or a function
    // argument of another face, through the boxed entry
    // (`check_type_of_call::any_struct_slot`, `fn_face`); a name shared by
    // several bindings only makes more of them loose
    let read_as_value: HashSet<&str> = ast
        .exprs
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            Expr::Ident(n) if !callees.contains(&ExprId(i as u32)) => Some(n.as_str()),
            _ => None,
        })
        .chain(c.boxed_callees.by_name.keys().map(String::as_str))
        .chain(c.boxed_callees.bound.iter().map(String::as_str))
        .collect();
    let mut bound: HashMap<ExprId, (String, Option<String>)> = HashMap::new();
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::LetDecl {
            name,
            type_ann,
            init,
            ..
        } = s
        {
            bound.insert(*init, (name.clone(), type_ann.clone()));
        }
    });
    let typed_callbacks = typed_callback_sites(c, ast);
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        let Expr::Closure { fn_name, .. } = e else {
            continue;
        };
        if !fn_name.starts_with(prefix) || is_twin(fn_name) {
            continue;
        }
        let id = ExprId(i as u32);
        let typed_only = callees.contains(&id)
            || typed_callbacks.contains(&id)
            || bound.get(&id).is_some_and(|(name, ann)| {
                !read_as_value.contains(name.as_str())
                    && ann.as_deref().is_none_or(|a| same_face(c, a, fn_name))
            });
        if !typed_only && seen.insert(fn_name.as_str()) {
            out.push(fn_name.clone());
        }
    }
    out
}

/// The callees of the calls that pass their arguments as written: a
/// call whose argument list keeps a dynamic `...spread` runs through
/// the runtime spread kernel, which hands every argument as `any`.
fn typed_callees(ast: &Ast) -> HashSet<ExprId> {
    (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Call { callee, args } => {
                let spread = |a: &ExprId| matches!(ast.get_expr(*a), Expr::Spread { .. });
                (!args.iter().any(spread)).then_some(*callee)
            }
            _ => None,
        })
        .collect()
}

/// Does the binding annotation `ann` declare exactly the parameter
/// types of closure `fn_name`? A wider declared parameter
/// (`(s: any) => number` over `(s: string) => …`) lets a typed call
/// hand the closure what its slot cannot hold.
pub(super) fn same_face(c: &Checker, ann: &str, fn_name: &str) -> bool {
    let declared =
        crate::check_type_ann::resolve_type_ann_full(ann, &c.aliases, &[], &c.generic_alias_decls);
    match (declared, c.globals.get(fn_name)) {
        (Some(Type::Function(d, _)), Some(Type::Function(p, _))) => d == *p,
        _ => false,
    }
}
