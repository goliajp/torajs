//! The type annotation a receiver expression reads as, at one site.

use super::super::{Ast, Expr, ExprId};
use super::{Anns, lit_ann};

/// Resolve a receiver expression's type-annotation string.
/// - `Ident(n)` — the all_anns table (params + let anns + literal inits).
/// - `Call { callee: Member(inner, m) }` where `m` is an
///   identity-preserving Array method (answers the receiver's own
///   element type) — recurse on `inner`, so chained receivers
///   (`b.reverse().sort(cmp)`, RFC 20260705 chunk 554) reach the root
///   binding's annotation instead of preinferring `(any, any)`.
/// - `Member(inner, f)` — the declared type of field `f` on whatever
///   `inner` resolves to, nesting as deep as the path goes. A field
///   holds a container the same way a binding does, and its methods
///   are reached the same way: `o.fs.push(cb)` had no receiver type
///   at all, so the arrow it stores kept the parameter it gets with
///   no context and `o.fs[0](3)` answered -562949953421311.
/// - literal shapes — [`super::infer_lit_ann`].
///
/// `this_ann`, when given, is what `__this` names at this site, which
/// the flat table cannot answer (see
/// [`super::super::infer_closure_this_scope::this_anns_by_call`]).
pub(in crate::ast) fn resolve_receiver_ann(
    ast: &Ast,
    eid: ExprId,
    all_anns: Anns<'_>,
    this_ann: Option<&str>,
) -> Option<String> {
    const IDENTITY_PRESERVING: &[&str] = &[
        "reverse",
        "toReversed",
        "sort",
        "toSorted",
        "fill",
        "copyWithin",
        "with",
        "slice",
        "filter",
        "concat",
    ];
    match ast.get_expr(eid) {
        Expr::Ident(n) if n == "__this" && this_ann.is_some() => this_ann.map(str::to_string),
        Expr::Ident(n) => all_anns.get(n).cloned(),
        Expr::Member { obj, name } => {
            let obj_ann = resolve_receiver_ann(ast, *obj, all_anns, this_ann)?;
            super::super::infer_closure_lets::field_ann_of(ast, &obj_ann, name)
        }
        Expr::Call { callee, .. } => {
            let Expr::Member { obj, name } = ast.get_expr(*callee) else {
                return None;
            };
            if IDENTITY_PRESERVING.contains(&name.as_str()) {
                resolve_receiver_ann(ast, *obj, all_anns, this_ann)
            } else {
                None
            }
        }
        _ => lit_ann::array_lit_ann_at(ast, eid, all_anns),
    }
}
