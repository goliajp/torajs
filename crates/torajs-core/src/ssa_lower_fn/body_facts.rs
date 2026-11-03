//! What a function body can rely on before its first statement is
//! lowered (`ssa_lower_fn` step 5). Moved out of [`super`].

use crate::ast::{self, Stmt};
use crate::ssa_lower::LowerCtx;

/// What the body's statements can rely on before the first is lowered.
pub(super) fn seed_body_facts(
    ctx: &mut LowerCtx<'_>,
    name: &str,
    params: &[ast::Param],
    body: &[Stmt],
) {
    // the captures' annotations, then the parameters', which shadow
    // them; an iterator method's captures are its wrapper's
    let site = match ctx.ast.gen_env_methods.get(name) {
        Some(info) => info.wrapper_fn_name(ctx.ast),
        None => name.to_string(),
    };
    let captured = ctx.closure_capture_facts.get(&site).map(|f| f.anns.clone());
    let params_anns = params
        .iter()
        .filter_map(|p| Some((p.name.clone(), p.type_ann.clone()?)));
    for (n, a) in captured.into_iter().flatten().chain(params_anns) {
        if let Some(l) = ctx.locals.get(&n) {
            ctx.let_anns.insert(l.slot, a);
        }
    }
    crate::ssa_lower_ns_static_alias::seed_captures(ctx, &site);
    super::undef_params::seed_undef_sentinel_params(ctx, name, params);
    crate::ssa_lower_toplevel_globals::var_seed::register(ctx);
    super::fresh_this::seed_fresh_this(ctx, name, params, body);
    // Mutually recursive closure bindings need each other's boxes open
    // before the first of them mints.
    crate::ssa_lower_stmt_let_decl_recursive::hoist_forward_boxes(ctx, body.iter());
    super::this_guard::enter(ctx, name, params);
}
