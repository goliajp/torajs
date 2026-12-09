//! The bodies the program cannot reach, removed so neither the
//! optimizer nor the code generator spends time on what the link would
//! strip (`torajs_core::ssa::reach`): once between lowering and the
//! e-graph, and once more after it, when inlining has left callees
//! nothing calls.
//!
//! `TORAJS_PRE_EGRAPH_PRUNE_OFF=1` / `TORAJS_POST_EGRAPH_PRUNE_OFF=1`
//! keep every body at that point (bisect gates);
//! `TORAJS_PRE_EGRAPH_PRUNE_DIAG=1` prints the removed functions.
//!
//! After the first pruning, the declarations nothing names any longer
//! are dropped and the function ids renumbered
//! (`torajs_core::ssa::compact`), keeping those the e-graph and the
//! code generator look up by name. `TORAJS_PRE_EGRAPH_COMPACT_OFF=1`
//! keeps every declaration; `TORAJS_PRE_EGRAPH_COMPACT_DIAG=1` prints
//! the dropped names and every later lookup of one.

use torajs_core::ssa::{FuncId, Module};

pub fn prune_unreachable(module: &mut Module) {
    prune_then_compact(
        module,
        !off("TORAJS_PRE_EGRAPH_PRUNE_OFF"),
        !off("TORAJS_PRE_EGRAPH_COMPACT_OFF"),
    );
}

fn prune_then_compact(module: &mut Module, prune_on: bool, compact_on: bool) {
    if prune_on {
        prune(module, "pre-egraph");
    }
    if compact_on {
        compact(module);
    }
}

fn compact(module: &mut Module) {
    let diag = std::env::var_os("TORAJS_PRE_EGRAPH_COMPACT_DIAG").is_some();
    torajs_core::ssa::compact::set_diag(diag);
    let keep = looked_up_by_name();
    // the process exits soon after the link, and freeing these one by
    // one costs more than finding them
    let n = torajs_core::ssa::compact::compact_declarations(module, &keep, |f| {
        if diag {
            eprintln!("[pre-egraph-compact] removed: {}", f.name);
        }
        std::mem::forget(f);
    });
    if diag {
        eprintln!("[pre-egraph-compact] {n} declarations removed");
    }
}

/// The declarations compaction keeps whoever names them: those the
/// e-graph and the code generator look up by name.
pub(crate) fn looked_up_by_name() -> Vec<&'static str> {
    (torajs_egraph::func_ids::LOOKED_UP_BY_NAME.iter())
        .chain(&torajs_codegen::LOOKED_UP_BY_NAME)
        .copied()
        .collect()
}

/// Inlining has left callees nothing calls, and the escapes the
/// optimizer removed no longer keep their rows.
pub fn prune_after_egraph(module: &mut Module) {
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
/// unrooted ([`super::twin_rows::rows_reached`]), and every
/// other body goes. The link then judges the smaller module and keeps
/// no row dropped here: removing bodies only removes the escapes and
/// the roads to a prototype that keep one.
fn prune(module: &mut Module, at: &str) {
    let (_, live) = super::twin_rows::rows_reached(
        module,
        &torajs_codegen::reloc::CodegenHelper::ALL.map(|helper| helper.macho_name()),
    );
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

#[cfg(test)]
#[path = "prune_tests.rs"]
mod tests;
