//! The type annotation a literal receiver or argument spells.

use std::collections::HashSet;

use super::super::ns_alias::walk_stmts;
use super::super::type_ann::{array::suffix_array, kw};
use super::super::{Ast, BinOp, Expr, ExprId, Stmt};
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
        Expr::Number(_) => Some(kw::number()),
        Expr::String(_) => Some(kw::string()),
        Expr::Bool(_) => Some(kw::boolean()),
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
            Some(suffix_array(first))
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
    lit_ann_in(ast, eid, anns, false)
}

/// [`array_lit_ann_at`] of a literal that is itself an element of an
/// enclosing literal when `nested`.
fn lit_ann_in(ast: &Ast, eid: ExprId, anns: Anns<'_>, nested: bool) -> Option<String> {
    let Expr::Array(els) = ast.get_expr(eid) else {
        return infer_lit_ann(ast, eid);
    };
    let (&first, rest) = els.split_first()?;
    let first = elem_ann_at(ast, first, anns, nested)?;
    for &e in rest {
        if elem_ann_at(ast, e, anns, nested).as_deref() != Some(first.as_str()) {
            return None;
        }
    }
    Some(suffix_array(first))
}

/// The primitive type one element of [`array_lit_ann_at`]'s literal has.
///
/// Inside a `nested` literal, a binding that may hold an `any` value as
/// it is has none. `const n: number = anyv` binds the value `anyv` holds
/// unconverted (§14.3.1.2, §9.1.1.1.5), so the checker reads `n` as
/// `any` and types `[n]` `any[]`; a callback typed `number[]` would not
/// fit the `any[]` elements the outer literal hands it, and the program
/// would be refused. At the top level the type is only the callback
/// parameter's, which an `any` element fits, and the any lanes keep the
/// value as it is (`[n].map((x) => x + 1)` is `"51"`), so the annotation
/// stands there.
fn elem_ann_at(ast: &Ast, eid: ExprId, anns: Anns<'_>, nested: bool) -> Option<String> {
    match ast.get_expr(eid) {
        Expr::Ident(n) => anns
            .get(n)
            .filter(|a| matches!(a.as_str(), kw::NUMBER | kw::STRING | kw::BOOLEAN))
            .filter(|_| !nested || !anns.may_hold_box(ast, n))
            .cloned(),
        Expr::BinOp { op, left, right } => {
            let (l, r) = (
                elem_ann_at(ast, *left, anns, nested)?,
                elem_ann_at(ast, *right, anns, nested)?,
            );
            match op {
                BinOp::Add if l == r && l != kw::BOOLEAN => Some(l),
                BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Pow
                    if l == kw::NUMBER && r == kw::NUMBER =>
                {
                    Some(l)
                }
                _ => None,
            }
        }
        Expr::Array(_) => lit_ann_in(ast, eid, anns, true),
        _ => infer_lit_ann(ast, eid),
    }
}

/// The names of the bindings that may hold an `any` value as it is,
/// read over the whole program by name: one initialized with a read of
/// a value (a binding, a property, an element, a conditional, a cast),
/// which binds whatever that value is when it is `any`; one assigned
/// anything but a literal, which a store of an `any` value makes `any`
/// from its declaration; and one [`crate::let_widen`] types `any`
/// because a literal of another kind is stored into it (`let k = 1;
/// k = "s"`). A call or arithmetic initializer leaves its binding
/// typed: tr decodes it into the annotated type. That is this
/// compiler's convention, not the language's (a binding keeps the
/// value its initializer answers, unconverted).
pub(super) fn box_holders(ast: &Ast) -> HashSet<String> {
    let mut out = HashSet::new();
    let widened = crate::let_widen::collect_cross_type_widen_inits(ast, None);
    walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::LetDecl { name, init, .. } = s
            && (widened.contains(init)
                || matches!(
                    ast.get_expr(*init),
                    Expr::Ident(_)
                        | Expr::UndefSlot(_)
                        | Expr::Member { .. }
                        | Expr::OptChain { .. }
                        | Expr::Index { .. }
                        | Expr::OptIndex { .. }
                        | Expr::Ternary { .. }
                        | Expr::As { .. }
                ))
        {
            out.insert(name.clone());
        }
    });
    for e in &ast.exprs {
        if let Expr::Assign { target, value } = e
            && let Expr::Ident(n) = ast.get_expr(*target)
            && !matches!(
                ast.get_expr(*value),
                Expr::Number(_) | Expr::String(_) | Expr::Bool(_)
            )
        {
            out.insert(n.clone());
        }
    }
    out
}
