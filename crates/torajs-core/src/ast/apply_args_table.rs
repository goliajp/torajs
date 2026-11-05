//! The callee-side default tables the call-site passes read: which
//! leading params are hidden, and each FnDecl's paddable default list.
//! Moved out of `apply_args.rs` (file-size limit).

use super::{Ast, Expr, ExprId, Param, Stmt};
use std::collections::HashMap;

mod contested;

pub(crate) use contested::ContestedDefaults;

/// Peel a FnDecl's hidden leading params, leaving the user-facing ones.
///
/// A lifted closure leads with `__env`. An object-literal method (RFC
/// 20260714-objlit-accessor blade 1) leads with `__env, __this` — the
/// Member-call path supplies the receiver, so no call site counts it and
/// neither may the default / rest tables.
///
/// A CLASS method (`__cm_C__M`) leads with a bare `__this` and NO
/// `__env`, and its consumer below peels that itself (`defaults[1..]`).
/// So `__this` is only hidden here when it sits BEHIND `__env` —
/// stripping a leading one too would peel it twice and eat a real user
/// param ("expected 2 argument(s), got 1").
pub(crate) fn peel_hidden_params(params: &[Param]) -> &[Param] {
    // RFC 20260816-headless-argv-face — a head-less argv body leads
    // with the synthetic raw-argv pointer instead of a head param.
    // The direct-call terminal fills that slot from its own buffer,
    // so no call site counts it and neither may the default / rest
    // tables (leaving it in shifted every default one position and
    // made `f()` on `function f(a = 5)` refuse the call).
    if params.first().is_some_and(|p| p.name == "__torajs_argv") {
        return &params[1..];
    }
    if !params.first().is_some_and(|p| p.name == "__env") {
        return params;
    }
    let rest = &params[1..];
    if rest.first().is_some_and(|p| p.name == "__this") {
        return &rest[1..];
    }
    rest
}

/// The tables `apply_default_args` pads calls by: every FnDecl's
/// defaults, returned ([`collect_fn_defaults`]), and the defaults each
/// owner of a method name unrelated classes share binds itself, stored
/// on `ast` for the checker and the lowering ([`contested::collect`]).
pub(crate) fn collect_default_tables(ast: &mut Ast) -> HashMap<String, Vec<Option<ExprId>>> {
    ast.contested_defaults = contested::collect(ast);
    collect_fn_defaults(ast)
}

/// Map every FnDecl with at least one defaulted param to its
/// user-param default list (hidden leading params peeled).
/// Shared between `apply_default_args` (call-site padding) and
/// `apply_spread_args` (defaulted-slot ternary expansion).
pub(crate) fn collect_fn_defaults(ast: &Ast) -> HashMap<String, Vec<Option<ExprId>>> {
    let mut fn_defaults: HashMap<String, Vec<Option<ExprId>>> = HashMap::new();
    for s in &ast.stmts {
        if let Stmt::FnDecl {
            name,
            params,
            type_params,
            ..
        } = s
        {
            let mut user_params: &[Param] = peel_hidden_params(params);
            // A closure on the argv face leads its user params with the
            // synthetic argv pointer, and every call reaches it through
            // the boxed entry, which reads a missing slot as undefined.
            // Padding it with `undefined` (a moved default's pad) would
            // only change `arguments.length`; a default still evaluated
            // at the call site keeps its pad, one slot past the pointer.
            if let Some((head, rest)) = user_params.split_first()
                && head.name == "__torajs_argv"
            {
                if rest
                    .iter()
                    .all(|p| p.default.is_none_or(|d| is_undefined(ast, d)))
                {
                    continue;
                }
                user_params = rest;
            }
            // a this-first body carries the pointer right after its
            // head, which no call site spells either
            let unspelled: Vec<Param>;
            if user_params.iter().any(|p| p.name == "__torajs_argv") {
                unspelled = user_params
                    .iter()
                    .filter(|p| p.name != "__torajs_argv")
                    .cloned()
                    .collect();
                user_params = &unspelled;
            }
            if user_params.iter().any(|p| p.default.is_some()) {
                let mut defaults = paddable_defaults(user_params);
                unspell_type_var_absents(ast, type_params, &mut defaults);
                fn_defaults.insert(name.clone(), defaults);
            }
        }
    }
    fn_defaults
}

/// An optional parameter whose type mentions the callee's own type
/// variables (`x?: T`, `y?: T[]`) spells its absent value per
/// specialization, which no call site can name: the call site leaves
/// that slot to the plain `undefined` an omitted argument is
/// (§10.2.11 binds one either way).
fn unspell_type_var_absents(ast: &Ast, type_params: &[String], defaults: &mut [Option<ExprId>]) {
    for d in defaults.iter_mut() {
        if let Some(e) = *d
            && let Expr::Ident(n) = ast.get_expr(e)
            && let Some(ann) = n.strip_prefix(super::UNDEF_SLOT_MARKER)
            && crate::ast_throw_info::obj_cast::names_type_param(ann, type_params)
        {
            *d = None;
        }
    }
}

fn is_undefined(ast: &Ast, d: ExprId) -> bool {
    matches!(ast.get_expr(d), Expr::Ident(n) if n == "undefined")
}

/// The hidden-argc value for a call whose argument list
/// `apply_default_args` may have lengthened.
///
/// §10.4.4 CreateUnmappedArgumentsObject sizes `arguments` by the
/// arguments the call actually passed; a default never changes it.
/// The pad appends slots, so the lowered list overstates that count
/// (`k(1)` on `function (a, b = 5)` answered `arguments.length` 2).
///
/// Only a trailing run of pads that bind undefined drops out, an
/// optional parameter's typed spelling included (`b?: string` pads
/// `r.m()` with its `__undef_slot__` sentinel, which the any lane then
/// counted: `arguments.length` answered 2). A pad holding a call-site
/// default VALUE has to stay inside the count: the callee rebinds an
/// `any` slot at or past argc to `undefined`, and the boxed adapter
/// reads such a slot as absent — either way the default would be lost.
pub(crate) fn source_argc(ast: &Ast, call: ExprId, args: &[ExprId]) -> usize {
    let Some(&written) = ast.default_padded_argc.get(&call) else {
        return args.len();
    };
    let mut n = args.len();
    while n > written && binds_undefined(ast, args[n - 1]) {
        n -= 1;
    }
    n
}

/// A default that binds undefined: the plain `undefined`, or the
/// per-type sentinel an optional parameter's implicit default spells
/// for a pointer-shaped slot.
pub(crate) fn binds_undefined(ast: &Ast, d: ExprId) -> bool {
    matches!(ast.get_expr(d), Expr::Ident(n)
        if n == "undefined" || n.starts_with(super::UNDEF_SLOT_MARKER))
}

/// The paddable slots of a user-param list: the fixed prefix, with a
/// trailing rest position dropped.
///
/// A rest position is not an omitted argument the caller can supply.
/// What §10.2.11 owes an absent variadic tail is an EMPTY array, so
/// an `undefined` padded there lands IN the tail instead — `g()` on
/// `g(x = 5, ...r)` would answer `r.length` 1. The tail is the
/// callee's own; padding stops in front of it.
///
/// `apply_spread_args`, this table's other reader, indexes it up to
/// a separately computed arity — it never reaches past this, because
/// it skips variadic callees outright (`apply_rest_args` consumed
/// their spread sites already).
fn paddable_defaults(user_params: &[Param]) -> Vec<Option<ExprId>> {
    let fixed = match user_params.last() {
        Some(p) if p.is_rest => &user_params[..user_params.len() - 1],
        _ => user_params,
    };
    fixed.iter().map(|p| p.default).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str, is_rest: bool) -> Param {
        Param {
            name: name.into(),
            type_ann: None,
            default: None,
            is_rest,
        }
    }

    fn pd(name: &str, default: Option<ExprId>) -> Param {
        Param {
            name: name.into(),
            type_ann: None,
            default,
            is_rest: false,
        }
    }

    #[test]
    fn the_rest_position_is_not_a_paddable_slot() {
        let ps = vec![pd("x", Some(ExprId(0))), p("r", true)];
        assert_eq!(paddable_defaults(&ps), vec![Some(ExprId(0))]);
    }

    #[test]
    fn a_fixed_tail_keeps_every_slot() {
        let ps = vec![p("x", false), pd("y", Some(ExprId(0)))];
        assert_eq!(paddable_defaults(&ps), vec![None, Some(ExprId(0))]);
    }
}
