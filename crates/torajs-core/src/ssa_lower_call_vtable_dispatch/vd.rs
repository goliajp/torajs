//! Slot calls through an open class as direct calls to a declaration
//! (`TORAJS_VD_ALIAS=1`, under the conservative unit mode).
//!
//! A unit module compiled apart from the program cannot read a slot
//! number the program settles. A call whose receiver's static class
//! `C` is open therefore calls `__vd_<C>__<m>`, a declaration with the
//! slot's signature, instead of loading the slot. What the declaration
//! names is decided once the whole module is lowered ([`super::vd_bind`]):
//! the body `C` resolves `m` to when nothing below `C` declares `m`,
//! otherwise a body that reads the slot. The declaration has no body
//! the call could be found to not throw, so each such call is followed
//! by the throw check.
//!
//! The calls a unit would have to keep elsewhere stay as they are: a
//! generic specialization (`$$` suffix), a call split on an any-widened
//! argument, one that goes by name.

use crate::ast::ExprId;
use crate::ssa::{FuncId, SigId};
use crate::ssa_lower::LowerCtx;

pub(crate) const DECL_PREFIX: &str = "__vd_";

/// The declaration a slot call of `method` through static class
/// `class` calls.
pub(crate) fn decl_name(class: &str, method: &str) -> String {
    format!("{DECL_PREFIX}{class}__{method}")
}

/// Whether a slot call through static class `class` calls a `__vd_`
/// declaration.
pub(crate) fn open(ctx: &LowerCtx<'_>, class: &str) -> bool {
    ctx.ast.units.vd && ctx.ast.units.open.contains(class)
}

/// The static class of `recv` when it is open and the `__vd_` calls
/// are on.
pub(crate) fn open_class(ctx: &LowerCtx<'_>, recv: ExprId) -> Option<String> {
    let crate::check::Type::ClassRef(key) = ctx.expr_types.get(&recv)? else {
        return None;
    };
    let base = key.split('<').next().unwrap_or(key.as_str());
    open(ctx, base).then(|| base.to_string())
}

/// The declaration a slot call of `method` through open class `class`
/// calls, the call made on signature `sig`. Every such pair is declared
/// up front ([`super::vd_bind::declare`]) on the signature of the body
/// `class` resolves to; a call through the slot passes its receiver on
/// the base declarer's, whose first parameter is that class's own
/// instance, so the two agree past the receiver. A pair not declared,
/// or a signature that differs past the receiver, stops the build: the
/// call would otherwise fall back to a shape the unit cannot keep.
pub(crate) fn decl(ctx: &LowerCtx<'_>, class: &str, method: &str, sig: SigId) -> FuncId {
    let name = decl_name(class, method);
    let Some(&fid) = ctx.fn_table.get(&name) else {
        panic!("{name}: an open class's slot call has no declaration to call");
    };
    let row = |s: SigId| {
        let (params, ret) = &ctx.fn_sigs[s.0 as usize];
        (params.get(1..).map(<[_]>::to_vec), *ret, params.len())
    };
    let declared = ctx.fn_sig_ids.get(&fid).map(|s| row(*s));
    assert_eq!(
        declared,
        Some(row(sig)),
        "{name}: the slot call's signature is not the declaration's past the receiver"
    );
    fid
}

/// `v`, unless it is `None` for a call through an open class (`open`):
/// such a call has no lane but the slot's, and the build stops.
pub(crate) fn or_stop<T>(v: Option<T>, open: Option<&str>, method: &str, why: &str) -> Option<T> {
    if v.is_none()
        && let Some(c) = open
    {
        panic!("{}: {why}", decl_name(c, method));
    }
    v
}
