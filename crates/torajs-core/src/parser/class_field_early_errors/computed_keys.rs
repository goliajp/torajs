use crate::ast::{Ast, ExprId};

/// The computed-key expressions the class `decl_id` declares, in arena
/// order so a walk that records what it meets stays deterministic.
pub(super) fn class_computed_keys_of(ast: &Ast, decl_id: u32) -> Vec<ExprId> {
    let mut keys: Vec<ExprId> = ast
        .class_computed_keys
        .iter()
        .filter(|((_, sentinel), _)| {
            ast.class_computed_owner
                .get(sentinel)
                .is_some_and(|ids| ids.contains(&decl_id))
        })
        .map(|(_, &k)| k)
        .collect();
    keys.sort_by_key(|k| k.0);
    keys
}
