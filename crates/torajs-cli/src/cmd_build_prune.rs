//! The bodies the program cannot reach, removed so neither the
//! optimizer nor the code generator spends time on what the link would
//! strip (`torajs_core::ssa::reach`): once between lowering and the
//! e-graph, and once more after it, when inlining has left callees
//! nothing calls.
//!
//! `TORAJS_PRE_EGRAPH_PRUNE_OFF=1` / `TORAJS_POST_EGRAPH_PRUNE_OFF=1`
//! keep every body at that point (bisect gates);
//! `TORAJS_PRE_EGRAPH_PRUNE_DIAG=1` prints the removed functions.

use torajs_core::ssa::{FuncId, Module};

pub(crate) fn prune_unreachable(module: &mut Module) {
    if off("TORAJS_PRE_EGRAPH_PRUNE_OFF") {
        return;
    }
    prune(module, "pre-egraph");
}

/// Inlining has left callees nothing calls, and the escapes the
/// optimizer removed no longer keep their rows.
pub(crate) fn prune_after_egraph(module: &mut Module) {
    if off("TORAJS_POST_EGRAPH_PRUNE_OFF") {
        return;
    }
    prune(module, "post-egraph");
}

fn off(var: &str) -> bool {
    std::env::var_os(var).is_some_and(|v| v != "0")
}

/// The class-method rows are judged the way the link judges them, over
/// the bodies the program reaches with the dropped rows' columns left
/// unrooted ([`crate::cmd_build_twin_rows::rows_reached`]), and every
/// other body goes. The link then judges the smaller module and keeps
/// no row dropped here: removing bodies only removes the escapes and
/// the roads to a prototype that keep one.
fn prune(module: &mut Module, at: &str) {
    let (_, live) =
        crate::cmd_build_twin_rows::rows_reached(module, &torajs_codegen::RUNTIME_SYMBOLS);
    let removed = torajs_core::ssa::reach::remove_unreached(module, &live);
    diag(module, &removed, at);
}

fn diag(module: &Module, removed: &[FuncId], at: &str) {
    if std::env::var_os("TORAJS_PRE_EGRAPH_PRUNE_DIAG").is_some() {
        for f in removed {
            let name = &module.funcs[f.0 as usize].name;
            eprintln!("[{at}-prune] removed: {name}");
        }
        eprintln!("[{at}-prune] {} fns removed", removed.len());
    }
}
