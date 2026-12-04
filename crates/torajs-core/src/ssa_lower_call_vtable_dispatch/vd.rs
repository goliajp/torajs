//! Slot calls through an open class as direct calls to a declaration
//! (`TORAJS_VD_ALIAS=1`, under the conservative unit mode).
//!
//! A unit module compiled apart from the program cannot read a slot
//! number the program settles. A call whose receiver's static class
//! `C` is open therefore calls `__vd_<C>__<m>`, a declaration with the
//! slot's signature, instead of loading the slot. What the declaration
//! names is decided once the whole module is lowered ([`super::vd_bind`]):
//! the body `C` resolves `m` to when every instance a `C` may hold runs
//! that body, otherwise a body that reads the slot. The declaration has
//! no body the call could be found to not throw, so each such call is
//! followed by the throw check.
//!
//! The calls a unit would have to keep elsewhere stay as they are: a
//! generic specialization (`$$` suffix), a call split on an any-widened
//! argument, one that goes by name. A pair the module declares nothing
//! for (no body on its class's chain has a signature) keeps the slot.

use crate::ast::ExprId;
use crate::ssa::{FuncId, Operand, SigId, Type, ValueId};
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

/// The static class of `recv` when it is open, the `__vd_` calls are
/// on and the call is no generic specialization (its retarget
/// `suffix` is empty).
pub(crate) fn open_class(ctx: &LowerCtx<'_>, recv: ExprId, suffix: &str) -> Option<String> {
    let crate::check::Type::ClassRef(key) = ctx.expr_types.get(&recv)? else {
        return None;
    };
    let base = key.split('<').next().unwrap_or(key.as_str());
    (suffix.is_empty() && open(ctx, base)).then(|| base.to_string())
}

/// The owners and the slot of `method`, a call through an open class
/// (`open`) missing either stopping the build.
pub(crate) fn owners_and_slot(
    ctx: &LowerCtx<'_>,
    open: Option<&str>,
    method: &str,
) -> Option<(Vec<String>, u32)> {
    let owners = ctx.ast.method_owners.get(method).cloned();
    let owners = or_stop(owners, open, method, "no class declares it")?;
    let idx = ctx.ast.method_index.get(method).copied();
    Some((owners, or_stop(idx, open, method, "it has no slot")?))
}

/// The body of `method` the base declarer `owner` has, bare or under
/// the call's retarget `suffix`, and its signature; a call through an
/// open class (`open`) missing either stops the build.
pub(crate) fn base_body(
    ctx: &LowerCtx<'_>,
    open: Option<&str>,
    (method, owner, suffix): (&str, &str, &str),
) -> Option<(FuncId, SigId)> {
    let bare = format!("__cm_{owner}__{method}");
    let fid = (ctx.fn_table.get(&bare)).or_else(|| ctx.fn_table.get(&format!("{bare}{suffix}")));
    let fid = *or_stop(fid, open, method, "its base declarer has no body")?;
    let sig = ctx.fn_sig_ids.get(&fid).copied();
    let sig = or_stop(sig, open, method, "its base body has no signature")?;
    Some((fid, sig))
}

/// The declaration the member lane's call of `fn_name` (`fid`, the
/// body static class `class` resolves `method` to) names, when the call
/// reads the slot as one typed call (`slotted`) through an open class.
pub(crate) fn member_decl(
    ctx: &LowerCtx<'_>,
    (class, method, fn_name): (&str, &str, &str),
    slotted: bool,
    fid: FuncId,
) -> Option<FuncId> {
    let sig = ctx.fn_sig_ids.get(&fid).copied()?;
    let open = slotted && !fn_name.contains("$$") && open(ctx, class);
    decl(ctx, open.then_some(class)?, method, sig)
}

/// The declaration a slot call of `method` through open class `class`
/// calls, the call made on signature `sig`; `None` when the module
/// declares none for the pair, and the call reads the slot. Every pair
/// is declared up front ([`super::vd_bind::declare`]) on the signature
/// of the body `class` resolves to; a call through the slot passes its
/// receiver on the base declarer's, whose first parameter is that
/// class's own instance, so the two must agree past the receiver.
pub(crate) fn decl(ctx: &LowerCtx<'_>, class: &str, method: &str, sig: SigId) -> Option<FuncId> {
    let name = decl_name(class, method);
    let fid = *ctx.fn_table.get(&name)?;
    let row = |s: SigId| {
        let (params, ret) = &ctx.fn_sigs[s.0 as usize];
        (params.get(1..).map(<[_]>::to_vec), *ret, params.len())
    };
    if ctx.fn_sig_ids.get(&fid).map(|s| row(*s)) != Some(row(sig)) {
        panic!(
            "ssa-lower: `{method}` called through open class `{class}` takes other parameters \
             or answers another type than the body `{class}` resolves it to, so `{name}` has \
             no one signature a unit compiled apart could bind"
        );
    }
    Some(fid)
}

/// The call of declaration `d` with `argv`. Another module can still
/// bind a body to `d`, so the check after it always stays.
pub(crate) fn call(
    ctx: &mut LowerCtx<'_>,
    d: FuncId,
    argv: Vec<Operand>,
    ret: Type,
) -> (ValueId, crate::ssa::CallGroup) {
    ctx.call_user(d, argv, Some(ret)).split()
}

/// `v`, unless it is `None` for a call through an open class (`open`):
/// such a call has no lane but the slot's, and the build stops.
fn or_stop<T>(v: Option<T>, open: Option<&str>, method: &str, why: &str) -> Option<T> {
    if v.is_none()
        && let Some(c) = open
    {
        panic!(
            "ssa-lower: `{method}` called through open class `{c}` must read its slot, and \
             cannot: {why}"
        );
    }
    v
}
