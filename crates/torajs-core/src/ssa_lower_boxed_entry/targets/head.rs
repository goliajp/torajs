//! How a target's head params feed the adapter (split out of
//! `targets`).

use crate::ast::Ast;

/// Head-param classification of one FnDecl: `(first_is_env,
/// first_is_this, is_twin)`. Env-first (lifted closure) and
/// this-first (`__cm_` mono method) bodies feed the adapter's env
/// argument into their pointer-shaped head param. A `__cmany_`
/// twin's `__this` is an ANY param, not a pointer (blade 3, RFC
/// 20260804-method-rebind-generic-body): it must NOT ride the env
/// channel (the env ptr's raw bits are not a nanbox) — it maps as an
/// ordinary user param instead, and the guard-fail path calls the
/// adapter recv-first (receiver prepended in argv[0], any→any
/// pass-through). An argv-face twin (`__torajs_argv` right after
/// `__this`, the this-first argv lane) maps the same way, with the
/// receiver read off argv[0] ahead of the hidden slots and the
/// window shifted past it for the rest (`recv_leads`).
pub(super) fn head_shape(name: &str, params: &[crate::ast::Param]) -> (bool, bool, bool) {
    let head_is_this = params.first().is_some_and(|p| p.name == "__this");
    (
        params.first().is_some_and(|p| p.name == "__env"),
        head_is_this && name.starts_with("__cm_") && !name.starts_with("__cmany_"),
        head_is_this
            // Knife 3b (RFC 20260804-fn-this-channel) — the static
            // twin `__smany_` has the same any-typed `__this` head
            // and the same recv-first adapter shape. The ctor twin
            // `__ctorany_` (RFC 20260815 knife 2b) is the same shape
            // again: `(__this, __new_target, …user)`, every param
            // any — the value-parent super registry calls it through
            // this adapter.
            && (name.starts_with("__cmany_")
                || name.starts_with("__smany_")
                || name.starts_with("__ctorany_")),
    )
}

/// The SSA signature slots ahead of the user parameters that the AST
/// param list does not spell. Two skip counts since RFC
/// 20260810-indirect-argc-abi S1: the AST param list has no hidden
/// slot, the SSA sig of an `__env`-first body has the injected I64
/// `__torajs_argc` at position 1 — cutting both sides with one count
/// was the exact AST↔sig mis-align this split exists to prevent.
/// S1-T1 — the this-first method_argv family carries the same
/// sig-only slot (shared predicate: pass 1 / setup_fn_params / here),
/// and a head-less body (a class factory carrying its constructor's
/// channel, `arguments_object_ctor_factory`) has it at 0.
pub(super) fn sig_only_slots(
    ast: &Ast,
    name: &str,
    params: &[crate::ast::Param],
    first_is_env: bool,
    feeds_env: bool,
) -> usize {
    let this_hidden =
        crate::ssa_lower_pass_1::this_first_hidden_argc_pos(ast, name, params).is_some();
    let headless_hidden = !feeds_env
        && !this_hidden
        && crate::ssa_lower_pass_1::hidden_argc_pos(ast, name, params) == Some(0);
    usize::from(first_is_env) + usize::from(this_hidden) + usize::from(headless_hidden)
}

/// Per user slot, its literal default the adapter substitutes
/// ([`super::DfltLit::of_default`]), and whether its default is
/// the call site's to supply and no such literal: only the all-`any`
/// twin runs that one, so an `undefined` argument in the slot goes
/// there (`fit_tag::SlotTest::undef_misses`).
pub(super) fn defaults(
    ast: &Ast,
    params: &[&crate::ast::Param],
) -> (Vec<Option<super::DfltLit>>, Vec<bool>) {
    let lits: Vec<Option<super::DfltLit>> = (params.iter())
        .map(|p| (p.default).and_then(|d| super::DfltLit::of_default(ast, d)))
        .collect();
    let pads = (params.iter().zip(&lits))
        .map(|(p, lit)| {
            lit.is_none()
                && p.default.is_some_and(|d| {
                    !crate::ast::is_absent_default(ast, d) && crate::ast::twin_runs_default(ast, d)
                })
        })
        .collect();
    (lits, pads)
}

/// Per user slot, its parameter's name and type annotation.
pub(super) fn slot_params(params: &[&crate::ast::Param]) -> Vec<(String, Option<String>)> {
    (params.iter())
        .map(|p| (p.name.clone(), p.type_ann.clone()))
        .collect()
}
