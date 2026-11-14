//! A program's own binding of a builtin global's name, renamed apart.
//!
//! §9.1.2.1 GetIdentifierReference walks the environments outward
//! from the reference, so a `const String = …`, a parameter `Map`, a
//! `function parseInt() {}` or an imported `Error` answers every bare
//! `String` / `Map` / `parseInt` / `Error` in its scope before the
//! global object is asked. The compiler recognizes builtins by NAME
//! in many places — desugars that rewrite `Array(n)` or `new Date()`,
//! checker routes that type `Number(x)`, lowering lanes that fold
//! `String(x)` to a ToString kernel — and most of them only read the
//! spelling. With a user binding of the name in scope they answered
//! the builtin, silently: `const String = (v) => "u:" + v;
//! String(7)` printed `7`.
//!
//! Every such binding and every reference that resolves to it takes a
//! fresh spelling here, once, before any of those readers runs. A
//! reference that reaches the global object keeps the builtin's name,
//! so a name-keyed lane then sees exactly the calls it is right for,
//! and a program that binds no builtin name is not touched. Which
//! references reach a binding is the `globalthis_member_scope` walk's
//! answer, the same §9.1 scopes the `globalThis.X` rewrite uses.
//!
//! The rename cannot be observed: `.name` and the messages that quote
//! a binding read the source spelling back through
//! `renamed_binding_display` (NamedEvaluation of `const String = () =>
//! …`) and `nested_fn_names` (a `function String() {}`), as for the
//! parser's own kind split. A reference the parser synthesized to mean
//! the global (`synth_global_refs`: a template substitution's
//! `String(…)`, a for-in head's `Object`) is the builtin wherever it
//! sits and is never renamed.
//!
//! Declined, leaving the name as it was, where a rename could be seen
//! or the walk may not have seen every reference: a class declaration
//! of the name (its spelling is baked into private-name and computed-
//! key artifacts, annotations and parser tables), a named function or
//! class expression's own name, an export list or a closure capture
//! naming it, a sloppy script's top-level `var` / `function` (the
//! global object's own property, §16.1.7), and whatever
//! `rename::walk_covers` refuses.

use std::collections::HashSet;

use super::rename::walk_covers;
use super::{binds_anywhere, class_names};
use crate::ast::desugar_with::walk::stmt_children;
use crate::ast::globalthis_member_scope::{script_global_props, take_census};
use crate::ast::{Ast, Expr, Param, Stmt};
use crate::globals_table::is_shadowable_global;

mod declared;
#[cfg(test)]
mod tests;

pub fn rename_builtin_shadows(ast: &mut Ast) {
    if !ast.census.binds_builtin_name {
        return;
    }
    let watch = declared::shadowing_names(ast);
    if watch.is_empty() {
        return;
    }
    let props = if ast.sloppy_script_goal {
        script_global_props(ast, &watch)
    } else {
        HashSet::new()
    };
    let census = take_census(ast, &watch, &props);
    let classes = class_names(ast, &watch);
    let mut names: Vec<&String> = watch.iter().collect();
    names.sort();
    for name in names {
        if props.contains(name)
            || classes.contains(name)
            || declared::pinned(ast, name)
            || !walk_covers(ast, &census, name)
        {
            continue;
        }
        let fresh = (0usize..)
            .map(|k| format!("{name}_bs{k}"))
            .find(|c| {
                !binds_anywhere(ast, c)
                    && !ast.exprs.iter().any(
                        |e| matches!(e, Expr::Ident(n) | Expr::New { class_name: n, .. } if n == c),
                    )
            })
            .expect("an unused spelling exists");
        for eid in census.user_refs.get(name).into_iter().flatten() {
            if ast.synth_global_refs.contains(eid) {
                continue;
            }
            match &mut ast.exprs[eid.0 as usize] {
                Expr::Ident(n) | Expr::New { class_name: n, .. } => *n = fresh.clone(),
                _ => {}
            }
        }
        // a namespace object's export list names the top-level local
        // a static `ns.<export>` read is retargeted at, and the table is
        // keyed by the `import * as` binding the object lands under
        for (_, local) in ast.namespace_bindings.values_mut().flatten() {
            if local == name {
                *local = fresh.clone();
            }
        }
        if let Some(fields) = ast.namespace_bindings.remove(name) {
            ast.namespace_bindings.insert(fresh.clone(), fields);
        }
        if rename_all_binders(ast, name, &fresh) {
            ast.nested_fn_names.insert(fresh.clone(), name.clone());
            move_fn_name_tables(ast, name, &fresh);
        }
        ast.renamed_binding_display.insert(fresh, name.clone());
    }
}

/// Every declaration of `old` takes `new`; answers whether one of them
/// was a function declaration.
fn rename_all_binders(ast: &mut Ast, old: &str, new: &str) -> bool {
    let mut fn_decl = false;
    let mut stmts = std::mem::take(&mut ast.stmts);
    for s in stmts.iter_mut() {
        fn_decl |= rename_binders(s, old, new);
    }
    ast.stmts = stmts;
    for e in ast.exprs.iter_mut() {
        if let Expr::ArrowFn { params, body, .. } = e {
            rename_params(params, old, new);
            for s in body.iter_mut() {
                fn_decl |= rename_binders(s, old, new);
            }
        }
    }
    fn_decl
}

fn rename_params(params: &mut [Param], old: &str, new: &str) {
    for p in params.iter_mut().filter(|p| p.name == old) {
        p.name = new.to_string();
    }
}

fn rename_binders(s: &mut Stmt, old: &str, new: &str) -> bool {
    let set = |n: &mut String| {
        if n == old {
            *n = new.to_string();
        }
    };
    let mut fn_decl = false;
    match s {
        Stmt::LetDecl { name, .. } | Stmt::UsingDecl { name, .. } => set(name),
        Stmt::FnDecl { name, params, .. } => {
            fn_decl = name == old;
            set(name);
            rename_params(params, old, new);
        }
        Stmt::ClassDecl {
            ctor,
            methods,
            static_methods,
            ..
        } => {
            if let Some(c) = ctor {
                rename_params(&mut c.params, old, new);
            }
            for m in methods.iter_mut().chain(static_methods.iter_mut()) {
                rename_params(&mut m.params, old, new);
            }
        }
        Stmt::Try {
            catch_param: Some(p),
            ..
        } => set(p),
        Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. } => set(var_name),
        Stmt::ImportDecl {
            default,
            namespace,
            named,
            ..
        } => {
            for n in default.iter_mut().chain(namespace.iter_mut()) {
                set(n);
            }
            for (n, alias) in named.iter_mut() {
                if alias.as_deref().unwrap_or(n) == old {
                    *alias = Some(new.to_string());
                }
            }
        }
        _ => {}
    }
    for c in stmt_children(s) {
        fn_decl |= rename_binders(c, old, new);
    }
    fn_decl
}

/// The name-keyed sets a function declaration's kind reaches the
/// passes through, moved to its new spelling: every declaration of
/// the old one has just been renamed.
fn move_fn_name_tables(ast: &mut Ast, old: &str, new: &str) {
    if ast.async_fns.remove(old) {
        ast.async_fns.insert(new.to_string());
    }
    if ast.async_generator_fns.remove(old) {
        ast.async_generator_fns.insert(new.to_string());
    }
    if let Some(n) = ast.gen_param_destr_prefix.remove(old) {
        ast.gen_param_destr_prefix.insert(new.to_string(), n);
    }
}

impl Ast {
    /// Record that a declaration binds `name`, for the parser at every
    /// binding it reads.
    pub(crate) fn note_bound_name(&mut self, name: &str) {
        self.census.binds_builtin_name = self.census.binds_builtin_name || watched(name);
    }

    /// `msg` with every spelling [`rename_builtin_shadows`] gave a
    /// binding read back as the source name, so a compile-time
    /// diagnostic quotes the program.
    pub fn source_names_in(&self, msg: &str) -> String {
        let mut out = msg.to_string();
        for (fresh, shown) in &self.renamed_binding_display {
            let ours = (fresh.strip_prefix(shown.as_str()))
                .and_then(|t| t.strip_prefix("_bs"))
                .is_some_and(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()));
            if ours && out.contains(fresh.as_str()) {
                out = replace_word(&out, fresh, shown);
            }
        }
        out
    }
}

/// `s` with each occurrence of `word` that no identifier character
/// touches replaced by `with`.
fn replace_word(s: &str, word: &str, with: &str) -> String {
    let ident = |c: Option<char>| {
        c.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$' || c == '%')
    };
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find(word) {
        let (head, tail) = rest.split_at(i);
        let after = &tail[word.len()..];
        out.push_str(head);
        let lone = !ident(head.chars().next_back()) && !ident(after.chars().next());
        out.push_str(if lone { with } else { word });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Whether `name` is shadowable at all; the filter `declared` applies.
fn watched(name: &str) -> bool {
    name != "eval" && is_shadowable_global(name)
}
