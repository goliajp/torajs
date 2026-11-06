//! §10.2.11 binds every parameter in one environment and initializes
//! them left to right, so a closure written in one default can read a
//! LATER parameter, and calling it before that parameter is bound is a
//! ReferenceError:
//!
//! ```text
//! (f = () => b, b = f()) => b          // ReferenceError
//! (a = (async () => b)(), b = 9) => a  // a rejected promise
//! ```
//!
//! Moved into the body, such a parameter is an ordinary local that
//! already holds the argument (or `undefined`) when the guards start, so
//! the dead zone has to be kept at run time: the closure-flag mechanism
//! of `closure_tdz_flag`, with the flag set right after the parameter's
//! own guard. A closure can only run if something calls it, so the flag
//! is needed only when a default between the closure's and the
//! parameter's own can run user code; `(f = () => b, b = 7)` keeps its
//! plain read. A default left on the call-site pad is evaluated before
//! any guard, so it never runs while a moved closure exists.

use super::{Ast, Conv};
use crate::ast::Param;
use crate::ast::closure_tdz_flag::expr_inert;
use crate::ast::desugar_generators_tdz_flag::{collect_sites_expr, rewrite_sites};

/// The parameters that keep their own names in the body — unannotated
/// or `any`; a typed one is read through its narrowed local.
pub(super) fn keep_names(params: &[Param]) -> Vec<(usize, String)> {
    params
        .iter()
        .enumerate()
        .filter(|(_, p)| p.type_ann.as_deref().is_none_or(|a| a.trim() == "any"))
        .map(|(i, p)| (i, p.name.clone()))
        .collect()
}

/// Plan one guard block's flags and rewrite the closure reads they
/// watch: `(param index, flag)` in parameter order, the flag to be set
/// once that parameter is bound.
pub(super) fn flag_later_params(
    ast: &mut Ast,
    keep: &[(usize, String)],
    conv: &[(usize, String, Conv)],
) -> Vec<(usize, String)> {
    let mut flags = Vec::new();
    for (j, name) in keep {
        let mut sites = Vec::new();
        let mut first: Option<(usize, u32)> = None;
        for (k, d) in moved_defaults(conv).filter(|(k, _)| k <= j) {
            let before = sites.len();
            collect_sites_expr(ast, d, name, false, false, &mut sites);
            if sites.len() > before && first.is_none() {
                first = Some((k, d.0));
            }
        }
        let Some((from, id)) = first else {
            continue;
        };
        let quiet = moved_defaults(conv)
            .filter(|(k, _)| (from..=*j).contains(k))
            .all(|(_, d)| expr_inert(ast, d));
        if quiet {
            continue;
        }
        let flag = format!("__tdzp{id}_{name}");
        rewrite_sites(ast, sites, name, &flag);
        flags.push((*j, flag));
    }
    flags
}

fn moved_defaults(
    conv: &[(usize, String, Conv)],
) -> impl Iterator<Item = (usize, crate::ast::ExprId)> + '_ {
    conv.iter().filter_map(|(k, _, kind)| match kind {
        Conv::Any(d) | Conv::TypedNarrow(d, _) => Some((*k, *d)),
        Conv::Relay => None,
    })
}
