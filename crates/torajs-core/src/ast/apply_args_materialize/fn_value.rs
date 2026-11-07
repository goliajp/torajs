//! The fn-VALUE lane (module doc "Guarded faces", the ArrowFn bullet):
//! a closure or function expression has no static callee, so no call
//! site can pad its defaults, and every default the guard may run
//! moves into its body.
//!
//! Two entries. The pass itself plans every arrow still in the arena.
//! [`materialize_declared_fn_value`] serves a nested `function`
//! declaration that the capture router turns into a function
//! expression AFTER this pass ran: its declaration was planned on the
//! FnDecl lane (Phase C), which leaves a typed default on the call-site
//! pad — and once the declaration is a value read through a binding,
//! nothing pads it (`function outer(k) { function f(y: number = k)
//! {…} return f; }` bound `y` to undefined, or refused the
//! zero-argument call outright).

use super::*;

/// One fn value's conversion plan, in param order. A default that
/// writes a binding (`n += 1`) moves too (see [`body_safe_default`]):
/// left on the pad, a call through the value never runs it. `later`:
/// whether a default's closure may capture a later parameter — not
/// for a declaration whose own guards already sit in the body, since
/// this block's flags could not see where those bind it.
pub(super) fn fn_value_conv(
    ast: &Ast,
    ei: usize,
    global_fns: &[String],
    aliases: &nullable::Aliases,
    later: bool,
) -> Vec<(usize, String, Conv)> {
    let Expr::ArrowFn { params, body, .. } = &ast.exprs[ei] else {
        return Vec::new();
    };
    // a default closure reading the value's outer scope runs in the
    // body like any other closure there: the value captures what it reads
    let scope = captured_scope(ast, params, body, global_fns);
    let reads_values =
        super::super::arguments_object_walkers::body_has_non_length_arguments_touch(ast, body);
    let lane = nullable::Lane::new(body, global_fns, reads_values, aliases);
    let mut conv = Vec::new();
    for (pi, p) in params.iter().enumerate() {
        let mut prior = closure_params(params, pi, later);
        prior.extend(scope.iter().cloned());
        if let Some(d) = converting_default(ast, p, global_fns, &prior) {
            conv.push((pi, p.name.clone(), Conv::Any(d)));
        } else if let Some(d) = lane.moved_default(ast, (params, pi), &prior) {
            conv.push((pi, p.name.clone(), Conv::Any(d)));
        } else if let Some((d, ann)) = converting_typed_default(ast, p, global_fns, &prior) {
            conv.push((pi, p.name.clone(), Conv::TypedNarrow(d, ann)));
        }
    }
    conv
}

/// What a function reads from the scopes around it, defaults included —
/// the captures it takes once it becomes a closure. An arrow default
/// capturing one of them can run in its body: the closure holding the
/// arrow holds the binding too. Phase C and both fn-value lanes admit
/// them, so they agree on what moves ([`materialize_declared_fn_value`]
/// depends on it).
pub(super) fn captured_scope(
    ast: &Ast,
    params: &[super::super::Param],
    body: &[Stmt],
    global_fns: &[String],
) -> Vec<String> {
    let mut bound: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
    bound.extend(global_fns.iter().cloned());
    crate::ast::free_vars::free_vars_of_fn(ast, &bound, &[], params, body)
}

/// Apply one fn value's plan: patch its params and splice the guards
/// at the head of its body.
pub(super) fn apply_fn_value_conv(ast: &mut Ast, ei: usize, conv: Vec<(usize, String, Conv)>) {
    let own_args =
        ast.fn_expr_exprs.contains(&ExprId(ei as u32)) && conv_reads_arguments(ast, &conv);
    let Expr::ArrowFn { params, .. } = &ast.exprs[ei] else {
        unreachable!()
    };
    let keep = later_tdz::keep_names(params);
    let (guards, pads) = build_guards_and_pads(ast, conv, &keep);
    let Expr::ArrowFn { params, body, .. } = &mut ast.exprs[ei] else {
        unreachable!()
    };
    patch_params(params, pads);
    let mut b = std::mem::take(body);
    if own_args {
        body_arguments::split_body_arguments(ast, &mut b);
    }
    // a class constructor throws on [[Call]] before any default runs
    // (§10.2.1 step 2 precedes FunctionDeclarationInstantiation)
    let head = crate::ast::sloppy_this_prologue::directive_prologue_len(&b, &ast.exprs);
    let at = head
        + usize::from(
            b.get(head)
                .is_some_and(|s| crate::ast::capturing_classes::new_target::is_call_guard(ast, s)),
        );
    splice_guards(&mut b, guards, at, &ast.exprs);
    if let Expr::ArrowFn { body, .. } = &mut ast.exprs[ei] {
        *body = b;
    }
}

/// See the module doc. The declaration's own Phase C guards already
/// sit at the head of the body, in param order, and every one of them
/// belongs to a LATER parameter than any default converted here:
/// Phase C, once it moves one default into the body, moves every later
/// one it can (`collect_fn_conv`'s `moved`), and what it could not move
/// this lane cannot either. So this block goes in front of them all
/// and the defaults still run in parameter order (§10.2.11).
///
/// A default neither lane can move is refused: left on the pad, no call
/// of the value would evaluate it, and §10.2.11 owes the evaluation.
pub(crate) fn materialize_declared_fn_value(ast: &mut Ast, eid: ExprId, name: &str) {
    let global_fns = top_fn_names(ast);
    let ei = eid.0 as usize;
    let conv = fn_value_conv(ast, ei, &global_fns, &nullable::Aliases::default(), false);
    if !conv.is_empty() {
        apply_fn_value_conv(ast, ei, conv);
    }
    let Expr::ArrowFn { params, .. } = &ast.exprs[ei] else {
        unreachable!()
    };
    let stranded = params
        .iter()
        .find(|p| p.default.is_some_and(|d| !is_absent_default(ast, d)));
    if let Some(p) = stranded {
        panic!(
            "the default of parameter `{}` of `{name}`, a nested \
             function that reads its enclosing scope (§10.2.11 evaluates it in the \
             function's own scope, and this shape cannot move there yet)",
            p.name
        );
    }
}
