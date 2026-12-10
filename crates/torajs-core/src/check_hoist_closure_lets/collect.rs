//! The pass's scan of one statement list.

use std::collections::HashSet;

use crate::ast::{Ast, Expr, Stmt};

/// The list's closure-initialized bindings, and every name any of their
/// closures captures. `Stmt::Multi` is a transparent grouping that
/// shares the surrounding scope, so it flattens in; anything that opens
/// a scope of its own does not — that block runs this pass itself.
pub(super) fn collect<'a>(
    ast: &'a Ast,
    stmts: &'a [Stmt],
    decls: &mut Vec<(&'a str, &'a str, &'a Option<String>)>,
    plain: &mut Vec<(&'a str, &'a Option<String>, crate::ast::ExprId)>,
    captured: &mut HashSet<&'a str>,
) {
    // Ordinary bindings need the captures seen SO FAR, not the list's
    // union: one captured only by a closure declared after it is
    // already in scope by then and must stay an ordinary declaration.
    // The closure-initialized ones keep the union they have always
    // used — self-reference is the per-statement pass's case and does
    // not depend on this ordering.
    let mut seen: HashSet<&'a str> = HashSet::new();
    collect_inner(ast, stmts, decls, plain, captured, &mut seen);
}

fn collect_inner<'a>(
    ast: &'a Ast,
    stmts: &'a [Stmt],
    decls: &mut Vec<(&'a str, &'a str, &'a Option<String>)>,
    plain: &mut Vec<(&'a str, &'a Option<String>, crate::ast::ExprId)>,
    captured: &mut HashSet<&'a str>,
    seen: &mut HashSet<&'a str>,
) {
    for s in stmts {
        match s {
            Stmt::LetDecl {
                name,
                type_ann,
                init,
                ..
            } => {
                if let Expr::Closure { fn_name, captures } = ast.get_expr(*init) {
                    decls.push((name.as_str(), fn_name.as_str(), type_ann));
                    for c in captures {
                        captured.insert(c.as_str());
                        seen.insert(c.as_str());
                    }
                } else {
                    if seen.contains(name.as_str()) {
                        plain.push((name.as_str(), type_ann, *init));
                    }
                    // A closure minted DEEPER in the init (object-
                    // literal method, array element, `new` argument)
                    // forward-references the same way a closure init
                    // does — its captures mark later bindings for the
                    // plain hoist. Extra `seen` entries are harmless:
                    // they only matter when a later binding matches
                    // one, and matching means it was captured.
                    let mut nested: Vec<&str> = Vec::new();
                    crate::ast::nested_closure_captures::collect(ast, *init, &mut nested);
                    for c in nested {
                        captured.insert(c);
                        seen.insert(c);
                    }
                }
            }
            Stmt::Multi(inner) => collect_inner(ast, inner, decls, plain, captured, seen),
            // Every other statement position mints closures too — an
            // assignment, a call argument, a condition, a nested block
            // of this same region. §8.2.6 creates the block's lexical
            // bindings on entry, so one of those closures naming a
            // binding declared LATER in this list means THAT binding,
            // which is only resolvable if it hoists.
            other => {
                let mut caps: Vec<&str> = Vec::new();
                crate::ast::stmt_closure_captures::collect_stmt(ast, other, &mut caps);
                for c in caps {
                    captured.insert(c);
                    seen.insert(c);
                }
            }
        }
    }
}
