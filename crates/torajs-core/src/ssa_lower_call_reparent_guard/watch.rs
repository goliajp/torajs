//! Which class prototypes a program watches, and the class-touched
//! slot a guarded call tests (torajs-meta `classmeta::touched`).

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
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
/// watches (`watches_class_protos`). An init of a class of the injected
/// hierarchy never watches: it is the unit's, compiled once for every
/// program, and the program watches after calling it
/// ([`watch_registered`]).
pub(crate) fn emit_class_watch(ctx: &mut LowerCtx<'_>, tag: u32, proto: &Operand) {
    let init = crate::ast::unit_marks::stub::is_class_init(&ctx.ast.units, ctx.f.name.as_str());
    if !watches_class_protos(ctx) || init {
        return;
    }
    let watch = ctx.intrinsics.class_watch;
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Call(watch, vec![Operand::ConstI64(i64::from(tag)), *proto]),
    );
}

/// `CLASS_WATCH_REGISTERED("<C>")`, which main runs after the init of
/// class `<C>` of a linked unit: in a program that watches, watch the
/// prototype the init registered, read back off the registry as the
/// prologue's own writeback reads it (`proto_cell_raw`: a borrow, and
/// no reader of the registry the link's register judgment guards on).
/// The read is 0 when that judgment assumed the init away, and the
/// watch ignores what is no cell.
pub(crate) fn watch_registered(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    let [arg] = args else {
        return None;
    };
    let Expr::String(class) = ctx.ast.get_expr(*arg) else {
        return None;
    };
    let tag = *ctx.class_name_to_tag.get(&class.to_string_lossy_owned())?;
    if watches_class_protos(ctx) {
        let (raw, watch) = (ctx.intrinsics.proto_cell_raw, ctx.intrinsics.class_watch);
        let tag = Operand::ConstI64(i64::from(tag));
        let call = InstKind::Call(raw, vec![tag]);
        let bits = Operand::Value(ctx.f.append_inst(ctx.cur_block, call, Type::I64, None));
        let cell = InstKind::IntToPtr(bits);
        let proto = Operand::Value(ctx.f.append_inst(ctx.cur_block, cell, Type::Any, None));
        ctx.f
            .append_void(ctx.cur_block, InstKind::Call(watch, vec![tag, proto]));
    }
    Some(Operand::ConstI64(0))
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
