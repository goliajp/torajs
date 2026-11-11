//! Which class prototypes a program watches, and the class-touched
//! slot a guarded call tests (torajs-meta `classmeta::touched`).

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand};
use crate::ssa_lower::LowerCtx;

/// Whether the program watches its class prototypes: the census that
/// installs the guard (a re-parent, or a write that can reach a name)
/// is the one that can reach a prototype. A program it clears installs
/// no guard and leaves the class-touched table at zero, which the any
/// lane's struct arm then reads.
pub(super) fn watches_class_protos(ctx: &LowerCtx<'_>) -> bool {
    ctx.ast.program_reparents || ctx.ast.accessor_field_names.may_own_any()
}

/// `__torajs_class_watch(tag, proto)` before the register or the
/// unit wiring of prototype `proto` of class `tag`, in a program that
/// watches (`watches_class_protos`).
pub(crate) fn emit_class_watch(ctx: &mut LowerCtx<'_>, tag: u32, proto: &Operand) {
    if !watches_class_protos(ctx) {
        return;
    }
    let watch = ctx.intrinsics.class_watch;
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Call(
            watch,
            vec![Operand::ConstI64(i64::from(tag)), proto.clone()],
        ),
    );
}

/// The class-touched slot a call through `recv` tests: the receiver's
/// static class, whose slot a write to any prototype on its chain or
/// below it raises (`torajs-meta` `classmeta::touched`); the shared
/// last slot when the class has none.
pub(super) fn touched_slot(ctx: &LowerCtx<'_>, recv: ExprId) -> u32 {
    use torajs_abi::dynobj::CLASS_TOUCHED_ANY;
    crate::ssa_lower_member_obj_field::accessor_slot::class_key_of(ctx, recv)
        .and_then(|k| {
            let class = k.split('<').next().unwrap_or(&k);
            ctx.class_name_to_tag.get(class).copied()
        })
        .filter(|&t| (t as usize) < CLASS_TOUCHED_ANY)
        .unwrap_or(CLASS_TOUCHED_ANY as u32)
}
