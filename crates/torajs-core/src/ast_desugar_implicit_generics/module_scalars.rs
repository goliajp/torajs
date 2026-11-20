//! The module's top-level bindings whose every stored value is of one
//! scalar type, which a function body reading them can name its return
//! by.
//!
//! `let counter = 0; function bump() { counter += 1; return counter }`:
//! the return sniff sees only the function's own parameters and locals,
//! so `return counter` resists it and `bump` returns `any`. The binding
//! is the module's, and whether it holds a number is a fact about every
//! store into it across the whole program, not about `bump`: the
//! initializer and each `counter = value` (compound forms included, the
//! parser spells them that way) must sniff to the same type, read with
//! the bindings themselves at that type, and an update (`counter++`)
//! keeps a number a number (§13.4.2.1 - §13.4.5.1) but not a string or
//! a boolean. A binding some store does not settle is dropped, which
//! can unsettle a store into another one, so the drop runs to its
//! fixpoint, as the in-body sniff does (`implicit_generics_infer_rebind`).
//!
//! The walk is name-keyed and scope-blind, so a name only qualifies
//! when the program declares it exactly once, as a top-level `let` /
//! `const`: no parameter, local, catch or loop binding, function or
//! class anywhere shares it, and every store spelled with the name is
//! a store into this binding. A store whose target is a pattern holding
//! the name (a destructuring assignment) settles nothing. A `var` is
//! left out: it reads `undefined` before its initializer runs, which a
//! function called earlier would return. A binding the program
//! annotates is left out too: an annotated scalar slot may hold a value
//! of any kind (`let_widen`'s `Annotated`).

use crate::ast::type_ann::kw;
use std::collections::{HashMap, HashSet};

use crate::ast::desugar_with::walk::expr_children;
use crate::ast::{Ast, Expr, ExprId, Stmt, binds_to_params, infer_expr_ann_with};

/// Name → scalar annotation of every top-level binding that holds one
/// type of scalar wherever the program stores into it.
pub(super) fn module_scalars(ast: &Ast) -> HashMap<String, String> {
    let mut binds = candidates(ast);
    if binds.is_empty() {
        return binds;
    }
    let mut stores: HashMap<&str, Vec<ExprId>> = HashMap::new();
    let mut stepped: HashSet<&str> = HashSet::new();
    let mut patterned: HashSet<String> = HashSet::new();
    for e in &ast.exprs {
        match e {
            Expr::Assign { target, value } => match ast.get_expr(*target) {
                Expr::Ident(n) => stores.entry(n.as_str()).or_default().push(*value),
                Expr::Member { .. } | Expr::Index { .. } => {}
                _ => names_in(ast, *target, &binds, &mut patterned),
            },
            Expr::PostIncr { target, .. } => match ast.get_expr(*target) {
                Expr::Ident(n) => {
                    stepped.insert(n.as_str());
                }
                Expr::Member { .. } | Expr::Index { .. } => {}
                _ => names_in(ast, *target, &binds, &mut patterned),
            },
            _ => {}
        }
    }
    binds.retain(|name, ann| {
        !patterned.contains(name) && !(stepped.contains(name.as_str()) && ann != kw::NUMBER)
    });
    let no_sigs = HashMap::new();
    loop {
        let params = binds_to_params(&binds);
        let unsettled: Vec<String> = (binds.iter())
            .filter(|(name, ann)| {
                stores.get(name.as_str()).is_some_and(|values| {
                    values.iter().any(|v| {
                        infer_expr_ann_with(&ast.exprs, *v, &params, &binds, &no_sigs).as_ref()
                            != Some(*ann)
                    })
                })
            })
            .map(|(name, _)| name.clone())
            .collect();
        if unsettled.is_empty() {
            return binds;
        }
        for name in unsettled {
            binds.remove(&name);
        }
    }
}

/// The top-level unannotated `let` / `const` bindings declared nowhere
/// else, each at the scalar type its initializer sniffs to with no
/// binding in scope.
fn candidates(ast: &Ast) -> HashMap<String, String> {
    let mut top: HashMap<&str, (usize, ExprId)> = HashMap::new();
    let mut elsewhere: HashSet<String> = HashSet::new();
    for s in &ast.stmts {
        match s {
            Stmt::LetDecl {
                name,
                type_ann: None,
                init,
                is_var: false,
                ..
            } => {
                let slot = top.entry(name.as_str()).or_insert((0, *init));
                slot.0 += 1;
            }
            Stmt::LetDecl { name, .. } => {
                elsewhere.insert(name.clone());
            }
            _ => crate::ast::delete_bare_name::collect_declared_names(
                core::slice::from_ref(s),
                &mut elsewhere,
            ),
        }
    }
    let no_sigs = HashMap::new();
    (top.into_iter())
        .filter(|(name, (count, _))| *count == 1 && !elsewhere.contains(*name))
        .filter_map(|(name, (_, init))| {
            let ann = infer_expr_ann_with(&ast.exprs, init, &[], &HashMap::new(), &no_sigs)?;
            matches!(
                ann.as_str(),
                kw::NUMBER | kw::STRING | kw::BOOLEAN | kw::BIGINT
            )
            .then(|| (name.to_string(), ann))
        })
        .collect()
}

/// Insert into `out` every candidate name an identifier under `eid`
/// spells.
fn names_in(ast: &Ast, eid: ExprId, binds: &HashMap<String, String>, out: &mut HashSet<String>) {
    let mut stack = vec![eid];
    while let Some(e) = stack.pop() {
        if let Expr::Ident(n) = ast.get_expr(e)
            && binds.contains_key(n)
        {
            out.insert(n.clone());
        }
        stack.extend(expr_children(ast, e));
    }
}
