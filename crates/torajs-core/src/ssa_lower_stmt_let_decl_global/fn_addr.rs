//! M2 Phase B Stage 4 — the fn-addr let-decl lane of
//! [`crate::ssa_lower_stmt_let_decl_global`], moved out under the
//! file-size line (body verbatim).

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::{LocalInfo, LowerCtx};

/// M2 Phase B Stage 4 — `let f = global_fn`: FnSig slot with FnAddr
/// store. Returns false when init is not a bare global-fn ident.
pub(crate) fn try_lower_fn_addr_let(ctx: &mut LowerCtx, name: &str, init: ExprId) -> bool {
    // A closure capturing this name will inc and drop the slot as a
    // capture box (`ssa_lower_closure::write_captures` — a `FnSig` is
    // Copy, so it takes that arm unconditionally), and a capture box
    // keeps its refcount at `slot - 8`. The slot below is a bare
    // alloca, so that word is the callee frame's saved `lr`: the
    // closure's env drop decremented a return address and the program
    // died of `EXC_ARM_DA_ALIGN` with `pc == lr == <return addr> - 1`.
    // Let the general path claim the declaration instead — it is the
    // one that knows to heap-promote an escape-captured binding, the
    // same reason `try_sub_siblings` yields on `forward_capture_boxes`.
    if ctx.escape_captured_lets.contains(name) {
        return false;
    }
    let Expr::Ident(src_name) = ctx.ast.get_expr(init) else {
        return false;
    };
    if ctx.locals.contains_key(src_name) {
        return false;
    }
    let Some(fid) = ctx.fn_table.get(src_name).copied() else {
        return false;
    };
    let Some(sig_id) = ctx.fn_sig_ids.get(&fid).copied() else {
        return false;
    };
    let ty = Type::FnSig(sig_id);
    let slot = ctx.binding_slot_alloca(ty, name);
    let v = (ctx.f).append_inst(ctx.cur_block, InstKind::FnAddr(fid), ty, None);
    ctx.scans.shell_notes.note_addr(src_name);
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::Value(v), Operand::Value(slot), 0),
    );
    let cur_depth = ctx.scope_stack.len() - 1;
    ctx.locals.insert(
        name.to_string(),
        LocalInfo {
            slot,
            ty,
            moved: false,
            borrowed: false,
            boxed: false,
            copy_box: false,
            scope_depth: cur_depth,
        },
    );
    let top = ctx.scope_stack.last_mut().expect("scope frame");
    top.push(name.to_string());
    true
}
