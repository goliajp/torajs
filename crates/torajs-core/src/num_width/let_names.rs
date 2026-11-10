//! The `let` names a function body declares — a flat syntactic scan
//! with no analysis state behind it, which is why it sits beside the
//! constraint walk rather than inside it. `Scope` needs the set to
//! tell a block-local binding from an outer one, and `fallthrough`
//! needs it for the same reason at return sites.
//!
//! Block-insensitive on purpose: a name declared in any nested block
//! belongs to the function, and the width lattice joins over all of
//! its writes regardless of which block each one sits in. A nested
//! `FnDecl` is its own scope and stops the walk.

use crate::ast::Stmt;
use crate::ssa::id_hash::HashSet;

/// One binding the walk found: its name, plus the `LetDecl` it came
/// from when it is one (a for-of element binding and a catch param
/// are bindings too, but carry no initializer to read).
pub(super) type BindingVisit<'v> = &'v mut dyn FnMut(&str, Option<&Stmt>);

/// Flat (block-insensitive) collection of every `let` name in a fn
/// body. Nested FnDecls are their own scope and excluded.
pub(super) fn collect_let_names(s: &Stmt, out: &mut HashSet<String>) {
    walk_bindings(s, &mut |name, _| {
        out.insert(name.to_string());
    });
}

/// The walk itself — every binding site in a fn body, block-
/// insensitive, nested `FnDecl`s excluded. `collect_let_names` wants
/// the names; the const-int table (`analyze_tables`) wants the
/// initializers, so the walk hands both to the visitor.
pub(super) fn walk_bindings(s: &Stmt, f: BindingVisit) {
    walk(s, false, &mut |n, decl, _| f(n, decl));
}

/// The walk, also telling the visitor whether the binding is declared
/// directly in a `switch` clause, where every clause of the switch
/// sees it.
pub(super) fn walk_bindings_at(s: &Stmt, f: &mut dyn FnMut(&str, Option<&Stmt>, bool)) {
    walk(s, false, f);
}

fn walk(s: &Stmt, clause: bool, f: &mut dyn FnMut(&str, Option<&Stmt>, bool)) {
    match s {
        Stmt::LetDecl { name, .. } => {
            f(name, Some(s), clause);
        }
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            walk(then_branch, false, f);
            if let Some(eb) = else_branch {
                walk(eb, false, f);
            }
        }
        Stmt::While { body, .. } | Stmt::DoWhile { body, .. } => walk(body, false, f),
        Stmt::Labeled { body, .. } => walk(body, false, f),
        Stmt::For { init, body, .. } => {
            if let Some(i) = init {
                walk(i, false, f);
            }
            walk(body, false, f);
        }
        // W4 (D2) — the for-of element binding is a per-iteration let;
        // registering it makes its key resolvable so the elem-width
        // dep from the pre-built `src[i]` read lands on it, in the
        // same commit as the lowering sites that consume the table.
        Stmt::ForOf { var_name, body, .. } => {
            f(var_name, None, false);
            walk(body, false, f);
        }
        Stmt::ForOfSplitIter { body, .. } => walk(body, false, f),
        Stmt::Switch { cases, default, .. } => {
            for c in cases {
                for cs in &c.body {
                    walk(cs, true, f);
                }
            }
            if let Some(d) = default {
                for ds in d {
                    walk(ds, true, f);
                }
            }
        }
        Stmt::Try {
            body,
            catch_param,
            catch_body,
            finally_body,
            ..
        } => {
            // The catch binding is a slot like any other — it has to be
            // resolvable for the pending-throw join below to reach it.
            if let Some(p) = catch_param {
                f(p, None, false);
            }
            for bs in body {
                walk(bs, false, f);
            }
            for cs in catch_body {
                walk(cs, false, f);
            }
            if let Some(fb) = finally_body {
                for fs in fb {
                    walk(fs, false, f);
                }
            }
        }
        Stmt::Block(v) => v.iter().for_each(|bs| walk(bs, false, f)),
        // a declaration list, not a scope
        Stmt::Multi(v) => v.iter().for_each(|bs| walk(bs, clause, f)),
        _ => {}
    }
}
