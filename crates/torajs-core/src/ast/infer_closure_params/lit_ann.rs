//! The type annotation a literal receiver or argument spells.

use super::super::{Ast, BinOp, Expr, ExprId};
use super::Anns;

/* Resolve a literal expression's type ann string.
 * - `Array(els)`      → infer `T[]` from els[0]'s shape (literal
 *                       receiver path — `[1,2,3].map(x => ...)`).
 *                       Empty literal can't infer an element type;
 *                       skipped. Only homogeneous-typed literals
 *                       matter here since the existing `T[]` infra
 *                       requires homogeneous elements.
 * - `String`          → "string"
 * - `Number`          → "number"
 * Anything more exotic falls through unchanged (caller relies on
 * an explicit annotation upstream). */
pub(in crate::ast) fn infer_lit_ann(ast: &Ast, eid: ExprId) -> Option<String> {
    match ast.get_expr(eid) {
        Expr::Number(_) => Some("number".into()),
        Expr::String(_) => Some("string".into()),
        Expr::Bool(_) => Some("boolean".into()),
        Expr::Array(els) if !els.is_empty() => {
            /* Recurse on EVERY element — the `T[]` claim is only
             * sound for a homogeneous literal (the header comment
             * always said so, but the code sampled els[0] only, so
             * `[1, Symbol()].forEach(props => ...)` typed the
             * callback param "number" and the Any elem coerce threw
             * ToNumber(Symbol) at the use site — rotation 162
             * staging appeared case). A mixed or unrecognized
             * literal answers None and the callback params stay
             * `any`. */
            let first = infer_lit_ann(ast, els[0])?;
            for &e in &els[1..] {
                if infer_lit_ann(ast, e).as_deref() != Some(first.as_str()) {
                    return None;
                }
            }
            Some(format!("{first}[]"))
        }
        _ => None,
    }
}

/// [`infer_lit_ann`] over an array literal read at a site whose visible
/// bindings are `anns`: an element may also name a binding of a
/// primitive type, or combine such operands arithmetically (`[v, v]`,
/// `[k, k + 1]` with `const v = 2`, `k: number`). TS's best common type
/// of the literal reads each element's own type, so `[v, v].map(cb)`
/// hands `cb` numbers (§13.2.4.1 ArrayAccumulation stores the values as
/// they are).
pub(in crate::ast) fn array_lit_ann_at(ast: &Ast, eid: ExprId, anns: Anns<'_>) -> Option<String> {
    let Expr::Array(els) = ast.get_expr(eid) else {
        return infer_lit_ann(ast, eid);
    };
    let (&first, rest) = els.split_first()?;
    let first = elem_ann_at(ast, first, anns)?;
    for &e in rest {
        if elem_ann_at(ast, e, anns).as_deref() != Some(first.as_str()) {
            return None;
        }
    }
    Some(format!("{first}[]"))
}

/// The primitive type one element of [`array_lit_ann_at`]'s literal has.
fn elem_ann_at(ast: &Ast, eid: ExprId, anns: Anns<'_>) -> Option<String> {
    match ast.get_expr(eid) {
        Expr::Ident(n) => anns
            .get(n)
            .filter(|a| matches!(a.as_str(), "number" | "string" | "boolean"))
            .cloned(),
        Expr::BinOp { op, left, right } => {
            let (l, r) = (
                elem_ann_at(ast, *left, anns)?,
                elem_ann_at(ast, *right, anns)?,
            );
            match op {
                BinOp::Add if l == r && l != "boolean" => Some(l),
                BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Pow
                    if l == "number" && r == "number" =>
                {
                    Some(l)
                }
                _ => None,
            }
        }
        Expr::Number(_) | Expr::String(_) | Expr::Bool(_) => infer_lit_ann(ast, eid),
        _ => None,
    }
}
