//! The bodies the program cannot reach, removed between lowering and
//! the e-graph so neither the optimizer nor the code generator spends
//! time on what the link would strip (`torajs_core::ssa::reach`).
//!
//! `TORAJS_PRE_EGRAPH_PRUNE_OFF=1` keeps every body (bisect gate);
//! `TORAJS_PRE_EGRAPH_PRUNE_DIAG=1` prints the removed functions.

use torajs_core::ssa::Module;

pub(crate) fn prune_unreachable(module: &mut Module) {
    if std::env::var_os("TORAJS_PRE_EGRAPH_PRUNE_OFF").is_some_and(|v| v != "0") {
        return;
    }
    // every twin column stays a root: whether a row keeps it is the
    // link's judgment over the optimized module
    let removed =
        torajs_core::ssa::reach::prune_unreachable(module, &[], &torajs_codegen::RUNTIME_SYMBOLS);
    if std::env::var_os("TORAJS_PRE_EGRAPH_PRUNE_DIAG").is_some() {
        for f in &removed {
            eprintln!(
                "[pre-egraph-prune] removed: {}",
                module.funcs[f.0 as usize].name
            );
        }
        eprintln!("[pre-egraph-prune] {} fns removed", removed.len());
    }
}
