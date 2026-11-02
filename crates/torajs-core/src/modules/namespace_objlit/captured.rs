//! The namespace reads a frame around them would capture, kept as
//! members by `read_through_namespace`.

use crate::ast::{Ast, Expr, ExprId, Stmt};
use std::collections::{HashMap, HashSet};

/// The `<alias>.<field>` reads under a frame that binds the field's
/// landed name: rewritten to that name, the read would be captured by
/// the frame's own binding. The walk covers the top-level statements
/// and a class's computed keys; a read it does not reach keeps the
/// rewrite.
pub(super) fn captured_reads(ast: &Ast, aliases: &HashMap<String, String>) -> HashSet<ExprId> {
    let mut member_of: HashMap<ExprId, (ExprId, &str)> = HashMap::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        if let Expr::Member { obj, name } = e
            && let Expr::Ident(alias) = ast.get_expr(*obj)
            && let Some(first) = aliases.get(alias)
            && let Some((_, local)) = ast.namespace_bindings[first]
                .iter()
                .find(|(f, _)| f == name)
        {
            member_of.insert(*obj, (ExprId(i as u32), local.as_str()));
        }
    }
    let mut captured = HashSet::new();
    if member_of.is_empty() {
        return captured;
    }
    let names: Vec<String> = aliases.keys().cloned().collect();
    let side: Vec<Stmt> = (ast.class_computed_keys.values().copied())
        .chain(ast.class_computed_static_fields.iter().map(|r| r.2))
        .map(Stmt::Expr)
        .collect();
    for s in ast.stmts.iter().chain(side.iter()) {
        crate::ast::top_ref_frames(ast, s, &names, &mut |site, bound| {
            if let Some(&(member, local)) = member_of.get(&site)
                && bound.iter().any(|b| b == local)
            {
                captured.insert(member);
            }
        });
    }
    captured
}
