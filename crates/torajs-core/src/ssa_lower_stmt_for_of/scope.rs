//! The scope frames a for-of loop pushes: one for its index, one for
//! the body, each restoring the bindings it shadowed when it closes.

use crate::ssa::{Terminator, Type};
use crate::ssa_lower::{LocalInfo, LowerCtx};

/// Register `name` in the innermost scope frame, shadow-saving any
/// outer binding of the same name — the for-of `i` and element
/// bindings share this shape; only ty / moved / borrowed differ.
pub(crate) fn bind_scoped_local(
    ctx: &mut LowerCtx,
    name: &str,
    slot: crate::ssa::ValueId,
    ty: Type,
    moved: bool,
    borrowed: bool,
    boxed: bool,
) {
    let cur_depth = ctx.scope_stack.len() - 1;
    if let Some(prev) = ctx.locals.get(name).copied()
        && prev.scope_depth < cur_depth
    {
        ctx.shadow_stack
            .last_mut()
            .expect("shadow frame")
            .push((name.to_string(), prev));
    }
    ctx.locals.insert(
        name.to_string(),
        LocalInfo {
            slot,
            ty,
            moved,
            borrowed,
            boxed,
            // a box bound here is `emit_capture_boxed(ty, ..)`'s
            copy_box: boxed && ty.is_copy(),
            scope_depth: cur_depth,
        },
    );
    ctx.scope_stack
        .last_mut()
        .expect("scope frame")
        .push(name.to_string());
}

/// Pop the body scope frame — drop-walk still-owned locals and
/// branch to the step block when the body fell through open, then
/// restore shadowed bindings.
pub(crate) fn close_body_scope(
    ctx: &mut LowerCtx,
    step_blk: crate::ssa::BlockId,
    body_open_at_end: bool,
) {
    let body_frame = ctx.scope_stack.pop().expect("for-of body scope");
    let body_shadows = ctx.shadow_stack.pop().expect("shadow frame");
    if body_open_at_end {
        // the block-close protocol, shared with every early exit out
        // of this frame
        ctx.emit_frame_drops(&body_frame);
        ctx.f.set_term(ctx.cur_block, Terminator::Br(step_blk));
    }
    for n in &body_frame {
        ctx.boxed_noncopy_lets.remove(n);
        ctx.locals.remove(n);
    }
    for (n, prev) in body_shadows {
        if ctx.binding_is_boxed_noncopy(&n, &prev) {
            ctx.boxed_noncopy_lets.insert(n.clone());
        }
        ctx.locals.insert(n, prev);
    }
}

/// Pop the frame that holds the index, restoring what it shadowed.
pub(super) fn close_index_scope(ctx: &mut LowerCtx) {
    let i_frame = ctx.scope_stack.pop().expect("for-of i scope");
    let i_shadows = ctx.shadow_stack.pop().expect("shadow frame");
    for n in &i_frame {
        ctx.locals.remove(n);
    }
    for (n, prev) in i_shadows {
        ctx.locals.insert(n, prev);
    }
}
