//! Accessor calls through a vtable slot.
//!
//! A subclass that redeclares an accessor pair overrides it exactly as
//! it would a method (§10.1.8.1 [[Get]] / §10.1.9.2 [[Set]] find the
//! subclass prototype's pair first), so each face of an overridden
//! pair takes a slot under its own symbol spelling, `<key>_get` /
//! `<key>_set` — the tail of the `__cm_<C>__<key>_get` body the slot
//! rows resolve to. A read or write through a receiver whose static
//! class has a redeclaring descendant loads the slot; one without such
//! a descendant keeps its direct call. The accessor walk has already
//! sent every site whose descendants the slot does not carry to the
//! any-member lane, so a slot found here covers them all.

use crate::ast::{ExprId, PropKey, mangle_key};
use crate::ssa::{FuncId, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_vtable_dispatch::cell_guard::Miss;
use crate::ssa_lower_call_vtable_dispatch::vd;

/// One face's slot: its index, its method-table name, its owners.
pub(crate) struct AccessorSlot {
    idx: u32,
    name: String,
    owners: Vec<String>,
    /// The receiver's static class when it is open and calls its
    /// `__vd_` declaration instead of reading the slot.
    open: Option<String>,
}

/// The receiver's full class key (a generic instantiation keeps its
/// arguments) when `obj` is statically a user class instance — the
/// key the accessor walks start from.
pub(crate) fn class_key_of(ctx: &LowerCtx<'_>, obj: ExprId) -> Option<String> {
    match ctx.expr_types.get(&obj)? {
        crate::check::Type::ClassRef(n)
            if ctx
                .ast
                .class_parents
                .contains_key(n.split('<').next().unwrap_or(n.as_str())) =>
        {
            Some(n.clone())
        }
        _ => None,
    }
}

/// The slot a site must read when a strict descendant of the
/// receiver's static class redeclares the pair; `None` when the
/// resolved body is the only one an instance can be wearing, or when
/// the method-table name belongs to a regular method rather than an
/// accessor face.
pub(crate) fn find(
    ctx: &LowerCtx<'_>,
    cls_key: &str,
    prop: &str,
    face_suffix: &str,
) -> Option<AccessorSlot> {
    let name = format!("{}{face_suffix}", mangle_key(&PropKey::from(prop)));
    if !ctx.ast.accessor_slots.contains(&name) {
        return None;
    }
    let idx = ctx.ast.method_index.get(&name).copied()?;
    let owners = ctx.ast.method_owners.get(&name)?;
    let static_class = cls_key.split('<').next().unwrap_or(cls_key);
    if !crate::ssa_lower_call_vtable_dispatch::overridden_below(ctx, static_class, owners) {
        return None;
    }
    let vd = vd::open(ctx, static_class);
    Some(AccessorSlot {
        idx,
        owners: owners.clone(),
        name,
        open: vd.then(|| static_class.to_string()),
    })
}

/// Whether the face read or written through `recv` goes by name, as
/// the any lane's [[Get]] / [[Set]]: `recv` is a view whose rows answer
/// the slot with other types than `fid`, the body the static class
/// resolves to (`by_name::applies`, which stops the build when the face
/// cannot go by name).
pub(crate) fn by_name(
    ctx: &LowerCtx<'_>,
    slot: Option<&AccessorSlot>,
    recv: ExprId,
    fid: FuncId,
) -> bool {
    let Some(slot) = slot else {
        return false;
    };
    let site = ctx.fn_sig_ids.get(&fid).copied();
    crate::ssa_lower_call_vtable_dispatch::by_name_applies(ctx, recv, &slot.name, site)
}

/// Whether the face of `name` read or written (`setter`) through `recv`
/// goes by name because `recv`'s class may hold an instance admitted
/// from another class (`Ast::class_crossings`) whose face is not the
/// static one, `fn_name`: its own accessor, a field, or none at all.
/// The classes at or below `recv`'s own are the slot's ([`find`]).
pub(crate) fn crossed(
    ctx: &LowerCtx<'_>,
    recv: ExprId,
    name: &str,
    (fn_name, setter): (&str, bool),
) -> bool {
    use crate::ast::accessor_lookup::{accessor_getter_in_chain, accessor_setter_in_chain};
    if ctx.ast.class_crossings.is_empty() {
        return false;
    }
    let Some(c) = super::class_name_of_expr(ctx, recv) else {
        return false;
    };
    let held = crate::check_assignable::class_crossing::held(
        &ctx.ast.class_parents,
        &ctx.ast.class_crossings,
        &c,
    );
    let own = |h: &String| crate::ast::method_owner_is_in_chain(&ctx.ast.class_parents, &c, h);
    held.iter().filter(|h| !own(h)).any(|h| {
        let hit = match setter {
            true => accessor_setter_in_chain(ctx.ast, h, name),
            false => accessor_getter_in_chain(ctx.ast, h, name),
        };
        hit.is_none_or(|hit| hit.fn_name != fn_name)
    })
}

/// Call the face through the slot. `fid` is the body the static class
/// resolves to (its specialization for a generic declarer): every row
/// of the slot shares its signature once the slot joins have run.
/// `decl_fn` is that body's declared name, so the specialization's
/// `$$` suffix can be read off `fid`'s name for the may-throw lookup.
pub(crate) fn emit_call(
    ctx: &mut LowerCtx<'_>,
    slot: &AccessorSlot,
    recv: ExprId,
    fid: FuncId,
    decl_fn: &str,
    argv: Vec<Operand>,
) -> Operand {
    let sig = ctx.fn_sig_ids[&fid];
    // through a view that may hold rows answering other types the
    // typed call fits none of them; that stops the build
    let by_name =
        crate::ssa_lower_call_vtable_dispatch::by_name_applies(ctx, recv, &slot.name, Some(sig));
    assert!(
        !by_name,
        "an accessor face goes by name only through its own lane"
    );
    let ret_ty: Type = ctx.f_ret_type_hint(fid);
    let fn_name = ctx.f_name_of(fid);
    let suffix = fn_name.strip_prefix(decl_fn).unwrap_or("");
    // through an open class, the declaration the module binds at its end
    let open = slot.open.as_deref().filter(|_| suffix.is_empty());
    if let Some(d) = open.and_then(|c| vd::decl(ctx, c, &slot.name, sig)) {
        let (v, group) = vd::call(ctx, d, argv, ret_ty);
        ctx.check_always(group, None);
        return Operand::Value(v);
    }
    let miss = face_miss(&slot.name);
    let vtable = crate::ssa_lower_call_vtable_dispatch::slot_names;
    let names = vtable(ctx, recv, &slot.name, suffix, &slot.owners);
    let bodies = ctx.slot_of(&names);
    let (v, group) = crate::ssa_lower_call_vtable_dispatch::emit_vtable_call(
        ctx,
        (slot.idx, sig),
        ret_ty,
        (argv, bodies),
        miss,
    );
    let asks = crate::ssa_lower::throw_calls::ask_names(&names);
    ctx.check_pending(group.asking(asks), None);
    v
}

/// How a face call whose receiver is no cell writes the key instead:
/// the any lane's [[Set]] of it, when the key is one the any lane looks
/// up as written. A read has no such answer: the [[Get]] off a number
/// is `undefined`, which the getter's typed answer cannot hold.
fn face_miss(face: &str) -> Option<Miss<'_>> {
    let key = face.strip_suffix("_set")?;
    let lookup = crate::ssa_lower_call_vtable_dispatch::by_name::dispatchable(key);
    lookup.then_some(Miss::Set(key))
}
