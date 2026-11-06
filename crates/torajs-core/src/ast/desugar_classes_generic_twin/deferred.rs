//! A plain method whose twin would only bind the arguments a call
//! through `any` hands over takes it after the check, where the types
//! tell which keys such a call may name
//! (`check_monomorph_any_widen::struct_escape::class_lossy`). Minted
//! here, every such method paid a clone of its body in `any`, checked,
//! lowered and linked with the dynamic runtime, in programs that never
//! call one through `any`.
//!
//! The clone the check makes is the mono's body with every parameter
//! retyped. That is the twin this desugar would mint only for a body
//! with nothing to restore: no static-dispatch call form
//! (`restore_dynamic_calls`), no default (the twin cloned here runs it
//! in `any`), no generic parameter (the twin of a generic method is
//! its one `$$anywv` instance), and a class that neither extends nor
//! is extended: the slot pass rewrites the parameters of the rows of
//! one slot (`vtable_slot`), and a call through a base's slot hands a
//! row the base's arguments.
//!
//! Only a key the program spells can be found named by a call: a
//! computed key (its `__ccm_` sentinel) and a key the runtime calls by
//! itself (`await` calls `then`, a conversion `toString` / `valueOf`,
//! `JSON.stringify` `toJSON`, iteration `next` / `return` / `throw`,
//! `Date.prototype.toJSON` `toISOString`, `Array.prototype.toString`
//! `join`, the `RegExp` methods `exec`, the `Set` methods `has` /
//! `keys` of their argument) keep the twin minted here.

use crate::ast::clone_body::BodyCloner;
use crate::ast::expr::{Expr, Param};
use crate::ast::{PropKey, mangle_key};

/// Record `mono` for the twin the check mints when it can stand in for
/// this one, and asks there whether a slot needs it; true when it was
/// recorded and this mint drops.
pub(super) fn defer(
    cloner: &mut BodyCloner<'_>,
    (mono, key): (&str, Option<&PropKey>),
    type_params: &[String],
    params: &[Param],
) -> bool {
    let Some(key) = key else {
        return false;
    };
    let class = (mono.strip_prefix("__cm_"))
        .and_then(|r| r.strip_suffix(&format!("__{}", mangle_key(key))));
    let lone = |c: &str| {
        let ps = &cloner.ast.class_parents;
        matches!(ps.get(c), Some(None)) && !ps.values().any(|p| p.as_deref() == Some(c))
    };
    if !class.is_some_and(lone) || key.as_str().is_none_or(runtime_called) {
        return false;
    }
    let static_form = cloner
        .map
        .values()
        .any(|id| match cloner.ast.get_expr(*id) {
            Expr::Call { callee, .. } => matches!(
                cloner.ast.get_expr(*callee),
                Expr::Ident(f) if f.starts_with("__cm_")
                    || f.starts_with("__dispatch_")
                    || f.starts_with("__supercall__")
            ),
            _ => false,
        });
    if static_form || !type_params.is_empty() || params.iter().any(|p| p.default.is_some()) {
        return false;
    }
    cloner
        .ast
        .deferred_cmany
        .insert(mono.to_string(), key.clone());
    true
}

/// Is a method under key `k` one the runtime may call by itself, or
/// one under a computed key?
fn runtime_called(k: &str) -> bool {
    k.starts_with("__")
        || matches!(
            k,
            "then"
                | "toString"
                | "valueOf"
                | "toJSON"
                | "toLocaleString"
                | "next"
                | "return"
                | "throw"
                | "toISOString"
                | "join"
                | "exec"
                | "has"
                | "keys"
        )
}
