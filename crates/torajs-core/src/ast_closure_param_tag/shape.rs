//! Whether an expression hands out a closure cell: the value-shape
//! predicate the param and return marking rounds of
//! [`super::tag_closure_arg_params`] share.

use std::collections::HashSet;

use crate::ast::{Ast, Expr, ExprId};

/// Closure-shaped value predicate shared by the param-arg and
/// return-site marking rounds: a closure literal, a closure-holding
/// ident, or a call to a fn whose return lane is closure-marked.
pub(crate) fn is_closure_shaped(
    ast: &Ast,
    eid: ExprId,
    closure_idents: &HashSet<String>,
    bound: &HashSet<ExprId>,
    ret_marked: &HashSet<String>,
) -> bool {
    closure_shape(ast, eid, closure_idents, ret_marked, Some(bound))
}

/// [`is_closure_shaped`] without the slot-read arm, for the returns of
/// an UNANNOTATED function: its return type is whatever the body
/// yields, so `function first(a: number[]) { return a[0] }` must not
/// read as returning a closure — `const inc = first(xs)` would join the
/// closure-holding names program-wide and a top-level function `inc`
/// would reach a retagged parameter unwrapped.
pub(super) fn is_closure_valued(
    ast: &Ast,
    eid: ExprId,
    closure_idents: &HashSet<String>,
    ret_marked: &HashSet<String>,
) -> bool {
    closure_shape(ast, eid, closure_idents, ret_marked, None)
}

fn closure_shape(
    ast: &Ast,
    eid: ExprId,
    closure_idents: &HashSet<String>,
    ret_marked: &HashSet<String>,
    slot_reads: Option<&HashSet<ExprId>>,
) -> bool {
    let again = |e| closure_shape(ast, e, closure_idents, ret_marked, slot_reads);
    match ast.get_expr(eid) {
        Expr::Closure { .. } => true,
        // a binding a slot read initializes holds what the slot held
        Expr::Ident(n) => {
            closure_idents.contains(n) || slot_reads.is_some_and(|b| b.contains(&eid))
        }
        // a method that hands back an element (`hs.at(i)`, `hs.pop()`)
        // reads a slot as an index does
        Expr::Call { callee, .. } => call_shaped(ast, (eid, *callee), ret_marked, slot_reads),
        // ANY member or index read: a fn value living in a slot is
        // Closure repr across the board — struct / class fn-typed
        // fields are `__cls`-retagged (`tag_struct_field_closure_types`),
        // fn-typed array elements are Closure-repr (chunk 733), and a
        // namespace-static fn value (`Math.sin` outside a call
        // position) lowers to the interned dispatcher cell (RFC
        // 20260719-ns-static-value-reify). Left unmarked, the `__fn(`
        // param keeps the bare-fn-pointer lane and `blr`s the cell's
        // heap header — the bug-327 SIGBUS family (third value shape:
        // test262 S12.9_A4 `DD_operator(Math.sin, ...)`; fourth:
        // `__t262_throws_runtime(o.f)`, the `{ f: top_fn }` field
        // read that crashed the eval-code `*-cntns-arguments-*`
        // family). Same approximation grade as the rest of this pass:
        // a member read that would have arrived as some other repr
        // over-marks the param, which costs direct dispatch but keeps
        // the shapes uniform — a fn-typed param's argument is a fn
        // value either way, so the retag stays sound.
        Expr::Member { .. } | Expr::Index { .. } => slot_reads.is_some(),
        // The value-passthrough operators hand one of their operands
        // straight through, so the shape question is the operands'.
        // Without this a `__fn(`-annotated return whose value was
        // `k > 0 ? f1 : f2` never got ret-marked: the annotation kept
        // the bare-fn-pointer lane while the value arrived as a
        // closure cell, and calling the result `blr`'d the cell's heap
        // header — EXIT=138, the same bug-327 SIGBUS family the rest
        // of this pass exists for (553-03; the alias spelling `type
        // Thunk = () => number` was right all along because it never
        // enters this lane at all).
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => again(*then_branch) || again(*else_branch),
        Expr::Nullish { lhs, rhs } => again(*lhs) || again(*rhs),
        Expr::BinOp {
            op: crate::ast::BinOp::LAnd | crate::ast::BinOp::LOr,
            left,
            right,
        } => again(*left) || again(*right),
        Expr::Sequence { right, .. } => again(*right),
        Expr::As { expr, .. } => again(*expr),
        Expr::Assign { value, .. } => again(*value),
        _ => false,
    }
}

/// A call hands back a closure cell: its callee does (see
/// [`callee_marked`]), or the call reads an element out of a slot.
fn call_shaped(
    ast: &Ast,
    (eid, callee): (ExprId, ExprId),
    ret_marked: &HashSet<String>,
    slot_reads: Option<&HashSet<ExprId>>,
) -> bool {
    callee_marked(ast, callee, ret_marked)
        || (slot_reads.is_some() && crate::check::face_slots::elem_source(ast, eid).is_some())
}

/// A call through `callee` hands back a closure cell: `callee` names a
/// ret-marked function, or is a call of a function whose closures all
/// return cells (`mk()()`, keyed as the nested return lane keys it).
pub(super) fn callee_marked(ast: &Ast, callee: ExprId, ret_marked: &HashSet<String>) -> bool {
    let (named, key): (ExprId, fn(&str) -> String) = match ast.get_expr(callee) {
        Expr::Call { callee: inner, .. } => (*inner, super::nested_ret::applied_key),
        _ => (callee, str::to_string),
    };
    matches!(ast.get_expr(named), Expr::Ident(n) if ret_marked.contains(&key(n)))
}
