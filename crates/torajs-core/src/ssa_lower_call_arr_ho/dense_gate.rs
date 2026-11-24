//! What a walk's source may go through while the walk runs, and the
//! gate a typed source's dense loop copy runs on every step for it.

use crate::ast::{Expr, ExprId};
use crate::ssa::Type;
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_arr_hole_gate::TypedGate;

/// May the source lose an index below the length the walk read?
#[derive(Clone, Copy)]
pub(crate) struct SourceChange {
    /// It may get shorter.
    pub(crate) shrink: bool,
    /// An index may become a hole.
    pub(crate) hole: bool,
}

/// The function a callback argument calls when the lowering calls it
/// directly: the same two shapes the devirtualized call takes.
fn direct_callback<'a>(ctx: &LowerCtx<'a>, cb: ExprId) -> Option<&'a str> {
    let ast = ctx.ast;
    match ast.get_expr(cb) {
        Expr::Closure { fn_name, .. } if ctx.fn_table.get(fn_name).is_some() => Some(fn_name),
        Expr::Ident(n) if !ctx.locals.contains_key(n) && ctx.fn_table.get(n).is_some() => Some(n),
        _ => None,
    }
}

/// The one question every array walk asks: what may happen to its
/// source while it runs. `site` is the walk's expression, `recv` the
/// source, `cb` the callback with the argument it is handed the
/// source in. Only a walk the width analysis proved stable
/// (`num_width::loop_stable`) skips the length test; the by-name scan
/// (`ast::hof_len_shrink`) can still gate a proven one.
pub(crate) fn source_change(
    ctx: &LowerCtx<'_>,
    site: ExprId,
    recv: ExprId,
    cb: Option<(ExprId, usize)>,
) -> SourceChange {
    use crate::ast::hof_len_shrink::{hof_len_may_shrink, hof_may_punch_hole, may_delete_element};
    let loops = ctx.num_f64_slots.loop_sources();
    let name = cb.and_then(|(c, _)| direct_callback(ctx, c));
    let proof = loops.stable(site, name).map(|s| s.proof);
    let stable = proof.is_some();
    let (by_name, punch) = cb.map_or((false, false), |(c, o)| {
        (
            hof_len_may_shrink(ctx.ast, recv, c, o),
            hof_may_punch_hole(ctx.ast, recv, c, o),
        )
    });
    let out = SourceChange {
        shrink: !stable || by_name,
        hole: punch || (!stable && (may_delete_element(ctx.ast) || loops.hooks())),
    };
    if std::env::var_os("TORAJS_NUM_WIDTH_STATS").is_some() {
        eprintln!(
            "[num_width] walk source: site={} proof={proof:?} by_name={by_name} shrink={} hole={}",
            site.0, out.shrink, out.hole
        );
    }
    out
}

/// The per-step gate a typed source's dense loop copy needs.
pub(crate) fn typed_dense_gate(
    ctx: &LowerCtx<'_>,
    elem_ty: Type,
    site: ExprId,
    recv: ExprId,
    cb: ExprId,
    o_param: usize,
) -> TypedGate {
    if elem_ty == Type::Any {
        return TypedGate::None;
    }
    let c = source_change(ctx, site, recv, Some((cb, o_param)));
    if c.hole {
        TypedGate::Present
    } else if c.shrink {
        TypedGate::Len
    } else {
        TypedGate::None
    }
}
