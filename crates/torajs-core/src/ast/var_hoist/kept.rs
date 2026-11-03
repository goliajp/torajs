//! Which of a scope's own `var` declarators the hoist keeps in a typed
//! slot instead of the `any` prelude one. The answer is asked twice: by
//! the hoist itself, and earlier by the pass that settles the reads a
//! function can make ahead of such a declaration
//! (`closure_tdz_flag::var_flag`), which has to name the same ones.

use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, ExprId, Param, Stmt};

/// The initializers of the declarators of `stmts`' own list that keep a
/// typed slot: an escape shape (`keeps`), the only `var` of the name in
/// the scope (§14.3.2 shares one binding across every same-name `var`,
/// which a second declarator's shape may not fit), and not a name the
/// scope already binds (`bound`: a parameter, or a function the script
/// declares), whose binding the `var` re-declares. A declarator in a
/// nested list never escapes: the `let` it would become is invisible to
/// the rest of the scope.
pub(crate) fn kept_inits(
    stmts: &[Stmt],
    bound: &[String],
    keeps: impl Fn(Option<&str>, ExprId) -> bool,
) -> HashSet<ExprId> {
    let mut counts: HashMap<String, Vec<ExprId>> = HashMap::new();
    count_var_names(stmts, &mut counts);
    stmts
        .iter()
        .filter_map(|s| match s {
            Stmt::LetDecl {
                name,
                type_ann,
                init,
                is_var: true,
                ..
            } if keeps(type_ann.as_deref(), *init)
                && counts.get(name).is_some_and(|v| v.len() == 1)
                && !bound.contains(name) =>
            {
                Some(*init)
            }
            _ => None,
        })
        .collect()
}

/// The names a function body's scope binds before its `var`s: the
/// parameters, and the bindings a destructuring parameter introduces.
pub(crate) fn fn_bound_names(ast: &Ast, params: &[Param], body: &[Stmt]) -> Vec<String> {
    let mut names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
    names.extend(super::destr_params::names(ast, body));
    names
}

/// The names a script binds before its `var`s: its function
/// declarations (§16.1.7 step 8 — a `var` of a function's name is the
/// function's binding). A module's `var`s re-declare nothing.
pub(crate) fn script_bound_names(ast: &Ast, top: &[Stmt]) -> Vec<String> {
    if ast.sloppy_script_goal {
        crate::ast::script_global_fns::toplevel_fn_decl_names(top)
    } else {
        Vec::new()
    }
}

/// Count every `var`-declared name in this stmt list, recursing the
/// same nested positions the rewrite walks (FnDecl bodies excluded —
/// their own hoist pass counts separately). Feeds the single-declaration
/// gate of [`kept_inits`].
pub(crate) fn count_var_names(stmts: &[Stmt], counts: &mut HashMap<String, Vec<ExprId>>) {
    for s in stmts {
        count_var_names_stmt(s, counts);
    }
}

fn count_var_names_stmt(s: &Stmt, counts: &mut HashMap<String, Vec<ExprId>>) {
    match s {
        Stmt::LetDecl {
            name,
            init,
            is_var: true,
            ..
        } => counts.entry(name.clone()).or_default().push(*init),
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            count_var_names_stmt(then_branch, counts);
            if let Some(eb) = else_branch.as_deref() {
                count_var_names_stmt(eb, counts);
            }
        }
        Stmt::Block(b) | Stmt::Multi(b) => count_var_names(b, counts),
        Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::Labeled { body, .. } => {
            count_var_names_stmt(body, counts)
        }
        Stmt::For { init, body, .. } => {
            if let Some(init_box) = init.as_deref() {
                count_var_names_stmt(init_box, counts);
            }
            count_var_names_stmt(body, counts);
        }
        Stmt::ForOfSplitIter { body, .. } | Stmt::ForOf { body, .. } => {
            count_var_names_stmt(body, counts)
        }
        Stmt::Try {
            body,
            catch_body,
            finally_body,
            ..
        } => {
            count_var_names(body, counts);
            count_var_names(catch_body, counts);
            if let Some(fb) = finally_body {
                count_var_names(fb, counts);
            }
        }
        Stmt::Switch { cases, default, .. } => {
            for case in cases {
                count_var_names(&case.body, counts);
            }
            if let Some(dflt) = default {
                count_var_names(dflt, counts);
            }
        }
        _ => {}
    }
}
