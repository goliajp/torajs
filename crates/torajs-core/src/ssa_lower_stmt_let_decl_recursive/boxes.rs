//! Opening a binding's capture box ahead of the closure that captures
//! it.

use std::collections::HashMap;

use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::{LocalInfo, LowerCtx};
use crate::ssa_lower_intrinsics_obj_capture::BoxKind;

/// The ordinary bindings whose box is up ahead of their declaration,
/// keyed by name and the scope depth the box is in, each with the
/// `(lifted closure fn, capture index)` of every env that took it. The
/// depth tells this binding from a nested block's own binding of the
/// name, which shadows it inside that block and never fills its box.
pub(crate) type ForwardBoxes = HashMap<(String, usize), Vec<(String, usize)>>;

/// The key of a box waiting for a declaration of `name` at the current
/// depth.
pub(crate) fn here(ctx: &LowerCtx, name: &str) -> (String, usize) {
    (name.to_string(), ctx.scope_stack.len() - 1)
}

/// Note that a closure's env took the box `name` resolves to, when that
/// is a box still waiting for its declaration.
pub(crate) fn note_capture_site(ctx: &mut LowerCtx, name: &str, site: (String, usize)) {
    let key = (name.to_string(), ctx.locals[name].scope_depth);
    if let Some(sites) = ctx.forward_capture_boxes.get_mut(&key) {
        sites.push(site);
    }
}

/// Give a binding a capture box holding null, register it, and answer
/// the box's value-slot pointer. Shared by both entry shapes so the
/// ownership bookkeeping is written once.
///
/// The box opens as a Copy box whatever `ty` provisionally says: no
/// run-time TDZ check stops a closure from writing it before the
/// declaration runs, and a Copy box never reads its value word as an
/// edge or a reference, so whatever lands there early is never taken
/// for a pointer. The declaration settles the kind ([`fill_forward_box`]).
pub(super) fn open_box(ctx: &mut LowerCtx, name: &str, ty: Type) -> crate::ssa::ValueId {
    let cur_depth = ctx.scope_stack.len() - 1;
    let alloc = ctx.intrinsics.capture_box_alloc[BoxKind::Copy as usize];
    let alloc = InstKind::Call(alloc, vec![Operand::ConstI64(0)]);
    let slot = ctx.f.append_inst(ctx.cur_block, alloc, Type::Ptr, None);
    ctx.boxed_noncopy_lets.insert(name.to_string());
    if let Some(prev) = ctx.locals.get(name).copied()
        && prev.scope_depth < cur_depth
    {
        let top_shadow = ctx.shadow_stack.last_mut().expect("shadow frame");
        top_shadow.push((name.to_string(), prev));
    }
    ctx.locals.insert(
        name.to_string(),
        LocalInfo {
            slot,
            ty,
            // The box owns the closure's stake and this frame owns the
            // box, so the scope-close walk has to reach it (the
            // `boxed_noncopy_lets` arm of the drop walk releases it).
            moved: true,
            borrowed: false,
            boxed: true,
            // the kind is settled later, by the declaration
            copy_box: false,
            scope_depth: cur_depth,
        },
    );
    ctx.scope_stack
        .last_mut()
        .expect("scope frame")
        .push(name.to_string());
    slot
}

/// Open `name`'s capture box HERE, in the ordinary-binding shape
/// [`hoist_forward_boxes`] gives a forward-referenced one: a
/// provisional `Any` box the declaration patches when it runs.
///
/// The switch lowerer needs the same thing for a different reason.
/// §14.12.4 gives the whole CaseBlock one declarative environment, so
/// a closure in one clause may capture a binding another clause
/// declares — and the clause bodies are sibling basic blocks. A box
/// minted where the declaration sits is defined in a block that does
/// not dominate the capture, and a constant scrutinee
/// (`switch (1) { case 0: let x; case 1: (function () { x; })(); }`)
/// deletes that block outright, leaving the capture reading a value
/// with no definition ("ValueId not allocated" at regalloc). Minting
/// it before the compare chain puts it where every clause can see it.
pub(crate) fn open_case_block_box(ctx: &mut LowerCtx, name: &str) {
    if ctx.is_main_fn && ctx.globals.contains_key(name) {
        return;
    }
    let key = here(ctx, name);
    if ctx.hoisted_closure_lets.contains(&key) || ctx.forward_capture_boxes.contains_key(&key) {
        return;
    }
    open_box(ctx, name, Type::Any);
    ctx.forward_capture_boxes.insert(key, Vec::new());
}

/// Settle a binding whose capture box went up before its declaration:
/// record the payload kind in the box, store the value into it and
/// replace the provisional type — on the local, and on every env slot
/// that already took it.
///
/// `open_box` did the registration (shadow save, scope push, the
/// `boxed_noncopy_lets` mark that makes both the capture write and the
/// scope-close release take the box path), so none of that repeats
/// here; only the type was left open, because an un-annotated init has
/// none until it lowers.
///
/// Ownership is the same ledger as the boxed arm above: the box holds
/// one stake and this frame holds the box. A value the init produced
/// outright transfers straight in; an alias-shaped one leaves its
/// source's stake alone and the box takes a share of its own.
pub(crate) fn fill_forward_box(
    ctx: &mut LowerCtx,
    name: &str,
    ty: Type,
    init_val: Operand,
    is_alias_init: bool,
    boxed_any: bool,
    sites: Vec<(String, usize)>,
) {
    if !ty.is_copy() && is_alias_init && !boxed_any {
        ctx.emit_owned_result_inc(init_val, ty);
    }
    // The frame releases a Copy payload's box through its own list,
    // keyed on the slot being Copy and escape-captured. `open_box` had
    // to mark the name on the non-Copy list to get the capture write
    // to take the byref path, and could not yet tell which payload
    // this would be; leaving it on both lists releases the same box
    // twice. A Copy slot answers byref on its own, so the mark has
    // done its work and comes off.
    if ty.is_copy() {
        ctx.boxed_noncopy_lets.remove(name);
    }
    let slot = ctx
        .locals
        .get(name)
        .expect("forward capture box registered the binding")
        .slot;
    // the box opened as a Copy box: record the kind of the value now
    // stored, with no call between the two for a collect to run in
    let kind = BoxKind::of(ty).flags() as i64;
    let retype = vec![Operand::Value(slot), Operand::ConstI64(kind)];
    let retype = InstKind::Call(ctx.intrinsics.capture_box_retype, retype);
    ctx.f.append_void(ctx.cur_block, retype);
    let store = InstKind::Store(init_val, Operand::Value(slot), 0);
    ctx.f.append_void(ctx.cur_block, store);
    for (fn_name, idx) in sites {
        if let Some(caps) = ctx.closure_captures.get_mut(&fn_name) {
            caps[idx].1 = ty;
        }
    }
    if let Some(info) = ctx.locals.get_mut(name) {
        info.ty = ty;
    }
}
