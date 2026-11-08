use super::mark_expr;
use crate::ast::Ast;

/// The parser records some expressions ONLY in a side table — the
/// statement tree never points at them, yet a live consumer reads
/// them by name or by owner id later. A computed member key
/// (`class C { [kk]() {} }` → `class_computed_keys`) is the proven
/// case: the gate caught mod-class-rename-002 losing a live class's
/// key when the first sweep treated tree-reachability as the whole
/// truth. Every VALUE-side ExprId table is a mark root; a key-side
/// table (`dstr_default_names` / …) needs nothing — a dead key simply
/// never gets looked up — unless a pass visits every key
/// (`gen_fn_exprs`, `async_fn_value_exprs`), which the sweep drops. Cost of the conservatism:
/// a dead copy's own side-table entries stay untombstoned, which is
/// the harmless "stray gets rewritten, never materialized" class.
pub(super) fn mark_side_table_roots(ast: &Ast, live: &mut [bool]) {
    for v in ast.speculative_cm_rewrites.values() {
        mark_expr(ast, *v, live);
    }
    for v in ast.cm_this_static_calls.values() {
        mark_expr(ast, *v, live);
    }
    for v in ast.objlit_computed_keys.values() {
        mark_expr(ast, *v, live);
    }
    for v in ast.class_computed_keys.values() {
        mark_expr(ast, *v, live);
    }
    for (_, _, v) in &ast.class_computed_static_fields {
        mark_expr(ast, *v, live);
    }
}
