//! `Object.fromEntries(entries)` with a RUNTIME entries array
//! (chunk 693, T-09) — the dynamic complement to the compile-time
//! lane (static pairs literal → ObjectLit fold, chunk 690
//! `ast::fold_fromentries`). An annotated binding holds the answer
//! as it is (`check_stmt_let_decl::any_layout_slot`).
//!
//! Both surviving receiver shapes route through one runtime
//! walker, `__torajs_anyv_from_entries` (torajs-meta), which is
//! kind-aware per slot and answers a fresh dynobj as a NaN-box
//! AnyValue — downstream member reads / prints ride the existing
//! dynobj lanes:
//! - `Type::Arr(_)` — a raw Arr pointer already satisfies the
//!   cell encoding; PtrToInt→IntToPtr exposes it as Any bits
//!   (the any_box writeback idiom).
//! - `Type::Map` / `Type::Set` (chunk 694) — same raw-pointer
//!   exposure (the hash cell is self-describing, no kind stamp);
//!   the walker rides `__torajs_map_iter_next` over a Map's storage
//!   and the iteration protocol over a Set.
//! - `Type::Any` — passed through; undefined / null / non-array
//!   cells throw a catchable TypeError inside the helper.
//!
//! - anything else (a generator or iterator object, a primitive) —
//!   boxed; the walker runs the iteration protocol over it, which
//!   throws the TypeError for a value that is not iterable.

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let (ns_id, m_name) = match ctx.ast.get_expr(callee) {
        Expr::Member { obj, name } => (*obj, name.clone()),
        _ => return None,
    };
    if m_name != "fromEntries" {
        return None;
    }
    let Expr::Ident(ns) = ctx.ast.get_expr(ns_id) else {
        return None;
    };
    if ns != "Object" {
        return None;
    }
    if args.is_empty() {
        return None;
    }
    // Peek the receiver type without committing: only Arr / Any
    // shapes take this arm (the let fast-path consumed the
    // struct-annotated shape before lower_expr reaches here).
    let arg_op = ctx.lower_expr(args[0]);
    // S309 — lower-and-drop trailing args (spec ignores them; their
    // evaluation side effects keep L-to-R order).
    for &a in args.iter().skip(1) {
        let _ = ctx.lower_expr(a);
    }
    let arg_ty = ctx.operand_ty(&arg_op);
    let any_bits = match arg_ty {
        Type::Any => arg_op,
        Type::Arr(_) | Type::Map | Type::Set => {
            if matches!(arg_ty, Type::Arr(_)) {
                // Stamp the elem kind (recursively — the chain covers
                // the inner pair arrays) so the walker's kind-aware
                // borrowed reads see a self-describing block instead
                // of UNSET. Hash cells need no stamp (the heap
                // header's type_tag routes the walker).
                ctx.emit_arr_mark_kind(&arg_op);
            }
            let as_i64 =
                ctx.f
                    .append_inst(ctx.cur_block, InstKind::PtrToInt(arg_op), Type::I64, None);
            let as_any = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::IntToPtr(Operand::Value(as_i64)),
                Type::Any,
                None,
            );
            Operand::Value(as_any)
        }
        // any other value (a generator or iterator object, a
        // primitive) boxes, and the walker iterates it or throws
        _ => ctx.box_to_any(arg_op),
    };
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(ctx.intrinsics.anyv_from_entries, vec![any_bits]),
        Type::Any,
        None,
    );
    // Chunk 744 — the walker borrows the receiver (per-entry reads,
    // never a consume), so an owned-shape arg (an array literal
    // built for this call) still holds its own stake here: release
    // it (733/742 container-store family; churn 300k per-iter
    // literal receivers leaked 64MB vs 6.3MB flat). Ident-read
    // receivers are borrows — no-op through the predicate.
    ctx.release_owned_temp(args[0], &arg_op);
    ctx.emit_throw_check(None);
    Some(Operand::Value(v))
}
