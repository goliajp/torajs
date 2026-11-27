//! The value side of one typed literal element: the declared element
//! type it is pinned to, its lowering, and the share its slot owes.

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// The element type of the declared array type `ty` annotated `ann`,
/// and the element's annotation.
pub(super) fn declared_elem(
    ctx: &LowerCtx<'_>,
    ty: Type,
    ann: Option<&str>,
) -> (Type, Option<String>) {
    let Type::Arr(id) = ty else {
        unreachable!("an array literal is pinned only to an array type")
    };
    let elem_ann = ann.and_then(|a| crate::ast_throw_info::elem_ann(ctx.ast, a));
    (ctx.arr_layouts[id.0 as usize], elem_ann)
}

/// The element `eid` lowered, pinned to the declared element type
/// `elem` when it is a literal of that type: the readers of the array
/// read every element at the declared element layout.
pub(crate) fn lower_pinned(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    elem: Option<&(Type, Option<String>)>,
) -> Operand {
    let Some((ty, ann)) = elem else {
        return ctx.lower_expr(eid);
    };
    ctx.pin_declared(
        crate::check_assignable::lit_pin::LitSite::ArrayElem,
        *ty,
        ann.as_deref(),
        eid,
    );
    let v = ctx.lower_expr(eid);
    ctx.let_declared_obj_layout = None;
    v
}

/// Chunk 570 — a named-binding elem is always a SHARE: local OR
/// global (the old `locals`-only lookup answered false for a
/// top-level source, so the slot stole the global's only ref and the
/// array's death freed it — UAF, probe-proven; 564 apply_borrow_rc_inc
/// mirror), moved bindings included (their cell is alive under the
/// canonical owner). Peel value-transparent `As` wrappers and a
/// comma's discarded left operand first, for
/// the reason the objlit field / assign-target / return siblings all
/// peel: `lower_as_cast` answers the inner operand untouched for a
/// heap source, so the inner read decides whether the slot owes a
/// share. Unpeeled, `[src as string]` stored the binding's pointer
/// bare and the array outlived the source's scope drop.
pub(super) fn elem_needs_inc(ctx: &LowerCtx<'_>, eid: ExprId, v: &Operand) -> bool {
    if !ctx.operand_ty(v).is_refcounted() {
        return false;
    }
    let src_eid = crate::ssa_lower_return_borrow::peel_passthrough(ctx.ast, eid);
    match ctx.ast.get_expr(src_eid) {
        Expr::Ident(name) => ctx.locals.contains_key(name) || ctx.globals.contains_key(name),
        Expr::Member { .. } | Expr::Index { .. } => true,
        // Hoisted regex-literal singleton (fn-scope LICM) — the slot
        // takes a share; see apply_borrow_rc_inc.
        Expr::Regex { .. } => true,
        _ => false,
    }
}

/// A Substr element (`["z", s[1]]`) must not store its view pointer
/// into a Str slot — the two block layouts diverge past the header,
/// so every downstream Str-layout read (join / print / sort) walks
/// garbage. Materialize the view to an owned Str (`substr_to_owned`;
/// the undefined sentinel propagates identity). The owned block
/// transfers into the slot, so the caller flips `inc_after` off;
/// fresh-view producers (index mint / method call) hand us the view's
/// only ref — drop it — while borrowed views (ident / member reads
/// off a live binding) stay with their owner.
pub(super) fn materialize_substr_elem(
    ctx: &mut LowerCtx<'_>,
    view: Operand,
    eid: ExprId,
) -> Operand {
    let cur_block = ctx.cur_block;
    let owned = ctx.f.append_inst(
        cur_block,
        InstKind::Call(ctx.intrinsics.substr_to_owned, vec![view]),
        Type::Str,
        None,
    );
    let src = crate::ssa_lower_return_borrow::peel_passthrough(ctx.ast, eid);
    let borrowed = matches!(ctx.ast.get_expr(src), Expr::Ident(_) | Expr::Member { .. });
    if !borrowed {
        ctx.emit_drop_value(view, Type::Substr);
    }
    Operand::Value(owned)
}
