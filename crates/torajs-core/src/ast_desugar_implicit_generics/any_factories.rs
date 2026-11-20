//! The class factories whose untyped parameters take `any` instead of a
//! type variable.

use crate::ast::type_ann::kw;
use crate::ast::{Ast, Param, Stmt};

/// Annotate every untyped non-rest param `any`.
pub(super) fn annotate_untyped_any(params: &mut [Param]) {
    for p in params.iter_mut() {
        if p.type_ann.is_none() && !p.is_rest {
            p.type_ann = Some(kw::any());
        }
    }
}

/// …and, whatever the program spells, the factories a runtime
/// consumer constructs through (`factory_always_admitted`).
pub(super) fn always_any_factories(ast: &Ast) -> std::collections::HashSet<String> {
    let heirs = crate::ssa_lower_boxed_entry::promise_heir_classes(ast);
    ast.stmts
        .iter()
        .filter_map(|s| match s {
            Stmt::FnDecl { name, .. } => name.strip_prefix("__new_"),
            _ => None,
        })
        .filter(|c| crate::ssa_lower_boxed_entry::factory_always_admitted(ast, &heirs, c))
        .map(|c| format!("__new_{c}"))
        .collect()
}
