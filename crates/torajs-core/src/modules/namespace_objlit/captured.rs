//! The namespace reads a frame around them would capture, kept as
//! members by `read_through_namespace`.

use crate::ast::{Ast, Expr, ExprId};
use std::collections::{HashMap, HashSet};

/// The `<alias>.<field>` reads under a frame that binds the field's
/// landed name: rewritten to that name, the read would be captured by
/// the frame's own binding. The landed name may be a repeat's alias
/// binding (`const later = first`), whose references `follow_aliases`
/// then turns into `first` — except under a frame that binds `first`,
/// where it leaves `later`, the copy, which a later write does not
/// reach. A frame binding either name therefore keeps the member.
///
/// The walk starts at each top-level statement; a class's computed
/// keys are reached through its declaration, under the frames around
/// it. A read the walk does not reach keeps the rewrite.
pub(super) fn captured_reads(
    ast: &Ast,
    aliases: &HashMap<String, String>,
    repeat_aliases: &[(String, String)],
) -> HashSet<ExprId> {
    // several members may share one alias site: a compound assignment
    // (`ns.x += 1`) reads and writes through the same object expression
    let mut member_of: HashMap<ExprId, Vec<(ExprId, [&str; 2])>> = HashMap::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        if let Expr::Member { obj, name } = e
            && let Expr::Ident(alias) = ast.get_expr(*obj)
            && let Some(first) = aliases.get(alias)
            && let Some((_, local)) = ast.namespace_bindings[first]
                .iter()
                .find(|(f, _)| f == name)
        {
            let followed = (repeat_aliases.iter())
                .find(|(later, _)| later == local)
                .map_or(local.as_str(), |(_, first)| first.as_str());
            let names = [local.as_str(), followed];
            member_of
                .entry(*obj)
                .or_default()
                .push((ExprId(i as u32), names));
        }
    }
    let mut captured = HashSet::new();
    if member_of.is_empty() {
        return captured;
    }
    let names: Vec<String> = aliases.keys().cloned().collect();
    for s in &ast.stmts {
        crate::ast::top_ref_frames(ast, s, &names, &mut |site, bound| {
            for (member, landed) in member_of.get(&site).into_iter().flatten() {
                if bound.iter().any(|b| landed.contains(&b.as_str())) {
                    captured.insert(*member);
                }
            }
        });
    }
    captured
}
