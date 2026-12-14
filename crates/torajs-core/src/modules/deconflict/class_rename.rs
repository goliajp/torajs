//! 423-01 knife D — full ClassDecl census rename.
//!
//! A class bakes its name at parse time into places a Fn/Let rename
//! never touches: `__priv_<C>__` member spellings (declaration side,
//! `Member`/`OptChain` reference side, and the `#x in o` key string),
//! the `__ccmk_<C>_<n>` computed-key hoists, the `__cm_gen_<C>__<m>`
//! generator forwarder decls, the `__cm_/__sm_<C>__` super-call
//! resolutions inside generator bodies, type-annotation strings, and
//! a set of name-keyed parser tables. Renaming the decl without
//! moving ALL of them turns today's loud collisions into silent
//! cross-module identity confusion (two `class C { #x }` sharing one
//! `__priv_C__x` brand — §13.10 `#x in o` answering true across
//! modules). So this file is the single place that does the whole
//! move; the census calls it wherever it renames a ClassDecl.
//!
//! Table-entry ownership: the parser merges same-named classes from
//! the entry and the lib into ONE name-keyed table row, so a rename
//! must decide which rows belong to the lib. Three mechanisms, in
//! preference order — (1) rows carrying an ExprId are split by the
//! lib's arena offset (exact); (2) rows whose key appeared or whose
//! value changed during the lib's parse (the snapshot diff taken by
//! `load_lib_section`) are the lib's (exact, and a changed value is
//! restored for the entry); (3) a remaining row whose key both sides
//! wrote identically is COPIED onto the mangle, gated on the lib
//! class actually having the member/ctor/parent in question — a
//! leftover row with no matching decl is a no-op for every consumer
//! (the knife-A `copy_fn_name_tables` posture).

use crate::ast::{Ast, PropKey, Stmt};

use super::class_scope::RenameScope;
use std::collections::HashSet;

/// Does any decl in the lib declare a TYPE PARAMETER spelled `name`?
/// The annotation rewrite below is a flat word-boundary substitution
/// over every ann string in the lib — it cannot tell a class
/// reference from a same-named type param, so the census DECLINES
/// the class mangle when one exists (today's loud collision beats a
/// silently retyped signature).
pub(in crate::modules) fn type_param_shadows(lib_section: &[Stmt], name: &str) -> bool {
    fn in_stmt(s: &Stmt, name: &str) -> bool {
        match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => in_stmt(inner, name),
            Stmt::FnDecl {
                type_params, body, ..
            } => type_params.iter().any(|t| t == name) || body.iter().any(|s| in_stmt(s, name)),
            Stmt::TypeDecl { type_params, .. } => type_params.iter().any(|t| t == name),
            Stmt::ClassDecl {
                type_params,
                ctor,
                methods,
                static_methods,
                ..
            } => {
                type_params.iter().any(|t| t == name)
                    || methods
                        .iter()
                        .chain(static_methods.iter())
                        .any(|m| m.type_params.iter().any(|t| t == name))
                    || ctor
                        .as_ref()
                        .is_some_and(|c| c.body.iter().any(|s| in_stmt(s, name)))
            }
            Stmt::Block(v) | Stmt::Multi(v) => v.iter().any(|s| in_stmt(s, name)),
            _ => false,
        }
    }
    lib_section.iter().any(|s| in_stmt(s, name))
}

/// 427-02 — a single-aliased CLASS request renames in the census
/// instead of at walk time: the walk's rename-in-place only followed
/// fn self-references, leaving every baked class artifact on the old
/// spelling. The census rename moves them all; `prep_lib_request`
/// re-points want/visibles at the alias so the walk injects the
/// already-renamed decl verbatim. Declines (keeping the shallow walk
/// rename) on any shadow, like every other census rename. Answers
/// whether the rename happened.
#[allow(clippy::too_many_arguments)]
pub(super) fn try_alias_rename(
    ast: &mut Ast,
    lib_section: &mut [Stmt],
    lib_expr_offset: usize,
    i: usize,
    name: &str,
    visibles: &std::collections::HashMap<&str, Vec<&str>>,
    delta: &LibTableDelta,
    hidden: &HashSet<String>,
    hidden_inject: &mut HashSet<String>,
    mangles: &mut std::collections::HashMap<String, String>,
    requested_renames: &mut Vec<(String, String)>,
) -> bool {
    let Some(vs) = visibles.get(name) else {
        return false;
    };
    let [alias] = vs.as_slice() else {
        return false;
    };
    if *alias == name
        || super::rebinds_elsewhere(ast, lib_section, lib_expr_offset, i, name)
        || super::rebinds_elsewhere(ast, lib_section, lib_expr_offset, i, alias)
        || type_param_shadows(lib_section, name)
    {
        return false;
    }
    let alias = alias.to_string();
    super::rename_top_decl(&mut lib_section[i], &alias);
    super::copy_fn_name_tables(ast, name, &alias);
    rename_class_artifacts(
        ast,
        lib_section,
        lib_expr_offset,
        i,
        name,
        &alias,
        delta,
        hidden,
        hidden_inject,
    );
    mangles.insert(name.to_string(), alias.clone());
    requested_renames.push((name.to_string(), alias));
    true
}

/// The whole knife-D move for one renamed class: called by the
/// census right after `rename_top_decl` pointed `lib_section[decl_idx]`
/// (an already-renamed ClassDecl) at `new`. `old` is the spelling
/// every baked artifact still carries.
#[allow(clippy::too_many_arguments)]
pub(super) fn rename_class_artifacts(
    ast: &mut Ast,
    lib_section: &mut [Stmt],
    lib_expr_offset: usize,
    decl_idx: usize,
    old: &str,
    new: &str,
    delta: &LibTableDelta,
    hidden: &HashSet<String>,
    hidden_inject: &mut HashSet<String>,
) {
    rename_class_artifacts_with_scope(
        &RenameScope::default(),
        ast,
        lib_section,
        lib_expr_offset,
        decl_idx,
        old,
        new,
        delta,
        hidden,
        hidden_inject,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn rename_class_artifacts_with_scope(
    class_scope: &RenameScope,
    ast: &mut Ast,
    lib_section: &mut [Stmt],
    lib_expr_offset: usize,
    decl_idx: usize,
    old: &str,
    new: &str,
    delta: &LibTableDelta,
    hidden: &HashSet<String>,
    hidden_inject: &mut HashSet<String>,
) {
    // `.name` reflection: the mangle is a compiler artifact, so the
    // class keeps reflecting its source spelling — the same
    // NamedEvaluation display table an anonymous class expression
    // uses (`class_globals` reads it for the `name` slot). The only
    // parse-time producers key on `__ClassExpr%<id>` synth names, so
    // a top-level decl never has a prior entry.
    let display = ast
        .class_expr_display_names
        .get(old)
        .cloned()
        .unwrap_or_else(|| old.to_string());
    ast.class_expr_display_names
        .entry(new.to_string())
        .or_insert(display);
    if ast.class_expr_inferred_names.contains(old) {
        ast.class_expr_inferred_names.insert(new.to_string());
    }
    migrate_name_keyed_tables(ast, &lib_section[decl_idx], old, new, delta);
    migrate_exprid_tables(class_scope, ast, lib_expr_offset, old, new);
    rewrite_member_spellings(&mut lib_section[decl_idx], old, new);
    rename_synth_decls(lib_section, old, new, hidden, hidden_inject);
    rewrite_arena_bakes(ast, lib_expr_offset, old, new);
    rewrite_anns(ast, lib_section, lib_expr_offset, &ClassRename { old, new });
}

/// The word substitution of one spelling over every annotation in the
/// lib, for a renamed binding that is not a class decl of the lib.
pub(super) fn rename_in_anns(
    ast: &mut Ast,
    lib_section: &mut [Stmt],
    lib_expr_offset: usize,
    old: &str,
    new: &str,
) {
    rewrite_anns(ast, lib_section, lib_expr_offset, &ClassRename { old, new });
}

/// The class rename's ann face: the word substitution, skipping a
/// decl whose own type parameter is spelled like the class.
struct ClassRename<'a> {
    old: &'a str,
    new: &'a str,
}

impl AnnRewrite for ClassRename<'_> {
    fn skips(&self, type_params: &[String]) -> bool {
        type_params.iter().any(|t| t == self.old)
    }

    fn rewrite(&self, ann: &str) -> Option<String> {
        let subst = [(self.old.to_string(), self.new.to_string())];
        Some(crate::ast::type_ann::subst::substitute_in_ann(ann, &subst))
    }
}

fn priv_prefix(class: &str) -> String {
    format!("__priv_{class}__")
}

fn swap_prefix(s: &str, old_pre: &str, new_pre: &str) -> Option<String> {
    s.strip_prefix(old_pre).map(|r| format!("{new_pre}{r}"))
}

/// Declaration-side `__priv_<C>__` member spellings on the renamed
/// class itself.
fn rewrite_member_spellings(decl: &mut Stmt, old: &str, new: &str) {
    let Stmt::ClassDecl {
        fields,
        ctor: _,
        methods,
        static_methods,
        static_init,
        ..
    } = (match decl {
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => inner.as_mut(),
        other => other,
    })
    else {
        return;
    };
    let (pre_old, pre_new) = (priv_prefix(old), priv_prefix(new));
    // A `#x` member's key carries the class name (`__priv_<C>__x`),
    // so the key itself is re-spelled; every such key is an
    // identifier, so `as_str` answers.
    for m in methods.iter_mut().chain(static_methods.iter_mut()) {
        if let Some(n) = m
            .name
            .as_str()
            .and_then(|s| swap_prefix(s, &pre_old, &pre_new))
        {
            m.name = PropKey::from(n);
        }
    }
    for (n, _) in fields.iter_mut() {
        if let Some(nn) = n.as_str().and_then(|s| swap_prefix(s, &pre_old, &pre_new)) {
            *n = PropKey::from(nn);
        }
    }
    for si in static_init.iter_mut() {
        if let crate::ast::StaticInit::Field(f) = si
            && let Some(nn) = f
                .name
                .as_str()
                .and_then(|s| swap_prefix(s, &pre_old, &pre_new))
        {
            f.name = PropKey::from(nn);
        }
    }
}

use crate::ast::ann_rewrite::{AnnRewrite, rewrite_anns};
mod synthetic;
use synthetic::{rename_synth_decls, rewrite_arena_bakes};
mod tables;
pub(in crate::modules) use tables::{LibTableDelta, diff_class_tables, snapshot_class_tables};
use tables::{migrate_exprid_tables, migrate_name_keyed_tables};
