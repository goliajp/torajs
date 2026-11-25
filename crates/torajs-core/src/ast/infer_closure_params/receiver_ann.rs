//! The type annotation a receiver expression reads as, at one site.

use super::super::written_call::written_member_call;
use super::super::{Ast, Expr, ExprId};
use super::{Anns, class_method, lit_ann};

/// Resolve a receiver expression's type-annotation string.
/// - `Ident(n)` — the all_anns table (params + let anns + literal inits).
/// - a call written `inner.m(..)` ([`written_member_call`]) where `m`
///   is an identity-preserving Array method (answers the receiver's
///   own element type) — recurse on `inner`, so chained receivers
///   (`b.reverse().sort(cmp)`) reach the root binding's annotation
///   instead of preinferring `(any, any)`.
/// - a call whose declaration writes that it returns a class instance:
///   a class's own method on a receiver of that class, or a function
///   (the `new C(..)` factory among them).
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
        // an await gives the operand's settled value, never a field
        // named `value`
        Expr::Member { .. } if ast.await_value_reads.contains(&eid) => None,
        Expr::Member { obj, name } => {
            let obj_ann = resolve_receiver_ann(ast, *obj, all_anns, this_ann)?;
            super::super::infer_closure_lets::field_ann_of(ast, &obj_ann, name)
        }
        Expr::Call { callee, .. } => match written_member_call(ast, eid) {
            Some(w) if w.face.is_some() => None,
            Some(w) => {
                let recv = resolve_receiver_ann(ast, w.recv, all_anns, this_ann)?;
                // a method of a class that returns an instance of one,
                // as its declaration writes (`a.each(f).each(g)`)
                if class_method::class_type(ast, &recv).is_some() {
                    let ret = class_method::class_method_ret(ast, &recv, w.method)?;
                    class_method::class_type(ast, &ret).is_some().then_some(ret)
                } else {
                    IDENTITY_PRESERVING.contains(&w.method).then_some(recv)
                }
            }
            None => match ast.get_expr(*callee) {
                Expr::Ident(f) => class_method::fn_class_ret(ast, f, all_anns.contains_key(f)),
                _ => None,
            },
        },
        _ => lit_ann::array_lit_ann_at(ast, eid, all_anns),
    }
}
