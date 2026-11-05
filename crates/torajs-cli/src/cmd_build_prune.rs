//! The bodies the program cannot reach, removed so neither the
//! optimizer nor the code generator spends time on what the link would
//! strip (`torajs_core::ssa::reach`): once between lowering and the
//! e-graph, and once more after it, when inlining has left callees
//! nothing calls and the twin columns the link keeps are known.
//!
//! `TORAJS_PRE_EGRAPH_PRUNE_OFF=1` / `TORAJS_POST_EGRAPH_PRUNE_OFF=1`
//! keep every body at that point (bisect gates);
//! `TORAJS_PRE_EGRAPH_PRUNE_DIAG=1` prints the removed functions.

use torajs_core::ssa::Module;

pub(crate) fn prune_unreachable(module: &mut Module) {
    if off("TORAJS_PRE_EGRAPH_PRUNE_OFF") {
        return;
    }
    // every twin column stays a root: whether a row keeps it is the
    // link's judgment over the optimized module
    prune(module, &[], "pre-egraph");
}

/// The twin columns are judged the way the link judges them
/// ([`crate::cmd_build_twin_rows::twin_rows_kept`]), over the module
/// before the removal; a column dropped here stays dropped when the
/// link judges the smaller module, since removing bodies only removes
/// the escapes and the roads to a prototype that keep one.
pub(crate) fn prune_after_egraph(module: &mut Module) {
    if off("TORAJS_POST_EGRAPH_PRUNE_OFF") {
        return;
    }
    let twins = crate::cmd_build_twin_rows::twin_rows_kept(module);
    prune(module, &twins, "post-egraph");
}

fn off(var: &str) -> bool {
    std::env::var_os(var).is_some_and(|v| v != "0")
}

fn prune(module: &mut Module, twins: &[bool], at: &str) {
    let removed =
        torajs_core::ssa::reach::prune_unreachable(module, twins, &torajs_codegen::RUNTIME_SYMBOLS);
    if std::env::var_os("TORAJS_PRE_EGRAPH_PRUNE_DIAG").is_some() {
        for f in &removed {
            let name = &module.funcs[f.0 as usize].name;
            eprintln!("[{at}-prune] removed: {name}");
        }
        eprintln!("[{at}-prune] {} fns removed", removed.len());
    }
}
