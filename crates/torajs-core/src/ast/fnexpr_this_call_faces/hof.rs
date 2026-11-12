//! The non-generator array HOF callback arm of
//! [`super::collect_call_position_face`], moved out whole so the
//! parent has room for its next arm.

use crate::ast::fnexpr_this_faces::{FacePatch, collect_face, collect_ident_face};
use crate::ast::{Expr, ExprId, Stmt};

/// Knife 4 — the non-generator HOF callback arm: any-lane receivers
/// (the kernels read the closure flag and seed argv[0] with the
/// thisArg or the buffer's undefined padding — §23.1.3's T), typed
/// ArrayLit-init receivers for the inlined-loop shapes that thread a
/// thisArg (the trio / predicate family / `flatMap`), Map / Set
/// receivers for `forEach` only, and the INLINE array-literal
/// receiver (`[1,2].forEach(<fn-expr>, thisArg)` — the
/// arraylit_recvs shape without the binding hop). Other receivers
/// keep today's loud reject. A variable-routed callback rides knife
/// 2's zero-alias profile; the HOF lowerings detect the promoted
/// binding through `fnexpr_recv_locals` (the Closure-shape detection
/// alone ran the loop with shifted args — probed rotation 260, fixed
/// same rotation).
#[allow(clippy::too_many_arguments)]
pub(super) fn collect_hof_cb_face(
    stmts: &[Stmt],
    exprs: &[Expr],
    fn_expr_exprs: &std::collections::HashSet<ExprId>,
    any_recvs: &std::collections::HashSet<String>,
    arraylit_recvs: &std::collections::HashSet<String>,
    mapset_recvs: &std::collections::HashSet<String>,
    obj: ExprId,
    name: &str,
    args: &[ExprId],
    patches: &mut Vec<FacePatch>,
    ident_cands: &mut Vec<(String, ExprId)>,
) {
    let mapset_ok = name == "forEach";
    let inline_arraylit = matches!(&exprs[obj.0 as usize], Expr::Array(_));
    // The Map / Set receiver written in place, for the same reason the
    // array literal one is here: `new Set([7])` is as certainly a Set
    // as the binding the census proves holds one, and the mint is the
    // only consumer of it. The censuses are of BINDING names, so
    // without this the two spellings of one program disagreed —
    // `const s = new Set([7]); s.forEach(f)` ran (rotation 597) and
    // `new Set([7]).forEach(f)` was an unclaimed-receiver refusal.
    let inline_mapset = mapset_ok
        && matches!(&exprs[obj.0 as usize], Expr::New { class_name, .. }
            if class_name == "Map" || class_name == "Set");
    if !inline_arraylit
        && !inline_mapset
        && !matches!(&exprs[obj.0 as usize], Expr::Ident(n)
        if any_recvs.contains(n)
            || arraylit_recvs.contains(n)
            || (mapset_ok && mapset_recvs.contains(n)))
    {
        return;
    }
    if let Some(cb) = args.first() {
        collect_face(stmts, exprs, *cb, fn_expr_exprs, patches);
        collect_ident_face(exprs, *cb, ident_cands);
    }
}
