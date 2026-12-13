//! What [`super::resolve_imports`] does once its worklist has drained:
//! the injected statements go into the program in dependency order,
//! and the bindings that point across modules are settled.

use crate::ast::{Ast, Stmt};
use crate::{lexer, parser};
use std::path::{Path, PathBuf};

use super::types_lane::optional::{self, Origins};
use super::{dyn_import, resolve_state, static_resolution};

/// Every file a walk visited, with its bytes.
pub(super) type ClosureFiles = Vec<(PathBuf, Vec<u8>)>;

/// What a whole walk hands back: the files it visited, the arena
/// ranges its built-in modules parsed into, the names of the
/// declarations those modules landed, those `test` and its mock module
/// landed, and what CommonJS asks of the link (`cjs::walk`).
pub(super) type Walked = (
    ClosureFiles,
    Vec<std::ops::Range<usize>>,
    crate::ast::unit_marks::BuiltinDecls,
    TestDecls,
    super::cjs::walk::Walked,
);

/// The names of the declarations the `test` module and the mock module
/// only it imports landed: the mock goes when no part of the program
/// can reach it (`ast::lower_builtin_wrapper_calls`).
#[derive(Default)]
pub struct TestDecls {
    pub test: std::collections::HashSet<String>,
    pub mock: std::collections::HashSet<String>,
}

/// Answers the files the walk visited and whether it wants the
/// import-time module bodies on (`dyn_body::DynBodies::wanted`), or
/// `None` for a walk that took them on and ended with them off
/// (`dyn_body::ended_off`).
pub(super) fn assemble(
    ast: &mut Ast,
    mut st: resolve_state::ResolveState,
    entry_seed: &static_resolution::EntrySeed,
    dyn_table: &dyn_import::DynTable,
) -> Result<Option<(Walked, bool)>, String> {
    if super::dyn_body::ended_off(&st) {
        return Ok(None);
    }
    // every import is read now: the specifiers recorded are spent, and
    // a module read apart gives up the types its files disagree on
    super::declaration::asked::forget();
    declare_late(ast, &mut st)?;
    st.declarations.retract_types(&mut st.injections_by_path);
    let optional_types = optional::retained(st.optional_types.take(), &mut st.injections_by_path);
    super::types_lane::inject_ambient_classes(ast, &mut st);
    super::module_scope::mark_foreign_reads(ast, &st, entry_seed);
    // §16.2.1.5/.6 post-BFS judgment + final assembly + dead-copy
    // sweep — see `splice::settle_and_splice`.
    st.ns.settle_star_names();
    let builtin_decls = builtin_decl_names(&st);
    let test_decls = test_decl_names(&st);
    super::splice::settle_and_splice(
        ast,
        &st.graph,
        st.injections_by_path,
        dyn_table,
        &st.ns,
        &st.ambiguous_locals,
        entry_seed,
        &st.ledger.nested,
        &st.dyn_bodies,
        &st.entry_self_bindings,
        &st.defer,
    )?;
    optional::publish(&mut ast.optional_members, optional_types);
    // after the splice: a poisoned candidate's placeholder binding is
    // minted for the aliases that share its object (`ns.shared`)
    st.repeat_aliases.append(&mut st.ns.shared);
    // The namespace read lands on whatever spelling the field claimed,
    // which may be a repeat's alias binding — so it goes first, and
    // the alias follow carries the new references to the binding.
    super::namespace_objlit::read_through_namespace(ast, &st.repeat_aliases);
    super::repeat_request::follow_aliases(ast, &st.repeat_aliases);
    super::repeat_request::defer_alias_copies(ast, &st.repeat_aliases);
    super::types_lane::inject_type_aliases(ast, &st.type_aliases, &st.landed_by_path);
    super::declaration::land_faces(ast, &st.declared_faces, &st.landed_by_path);
    let cjs = st.cjs.finish(ast, &st.defer);
    let walked = (
        st.closure_files,
        st.builtin_exprs,
        builtin_decls,
        test_decls,
        cjs,
    );
    Ok(Some((walked, st.dyn_bodies.wanted())))
}

/// The name of every declaration a built-in module landed.
fn builtin_decl_names(st: &resolve_state::ResolveState) -> crate::ast::unit_marks::BuiltinDecls {
    // a program that imports no built-in module has none
    if st.builtin_exprs.is_empty() {
        return Default::default();
    }
    (st.injections_by_path.iter())
        .filter(|(path, _)| super::load_builtin::is_builtin(path))
        .flat_map(|(path, stmts)| {
            let module = path.to_string_lossy();
            let module = module
                .strip_prefix(super::load_builtin::SCHEME)
                .unwrap_or(&module);
            let module = module.to_string();
            (stmts.iter().filter_map(super::decl_name)).map(move |n| (n, module.clone()))
        })
        .collect()
}

/// The declarations `test` and its mock module landed; none unless the
/// mock module did.
fn test_decl_names(st: &resolve_state::ResolveState) -> TestDecls {
    let landed = |name: &str| {
        (st.injections_by_path.get(Path::new(name)).into_iter())
            .flat_map(|stmts| stmts.iter().filter_map(super::decl_name))
            .collect()
    };
    let mock: std::collections::HashSet<String> = landed("node:internal/test_runner/mock");
    if mock.is_empty() {
        return TestDecls::default();
    }
    TestDecls {
        test: landed("node:test"),
        mock,
    }
}

/// The type declarations and faces of each JavaScript module whose
/// declaration file no walk read: a JavaScript importer reads none, and
/// a later TypeScript importer asking only for names already injected
/// walks nothing. Read once every importer has named the module, so the
/// file is the one every walk would have read and its faces count only
/// when the files its importers read give it the same ones.
///
/// The module was loaded already: its statements are read again apart
/// from the program's arena, whose tables keyed by a class's name a
/// second reading would write over.
fn declare_late(ast: &mut Ast, st: &mut resolve_state::ResolveState) -> Result<(), String> {
    let mut late: Vec<PathBuf> = (st.undeclared.iter())
        .filter(|p| st.declarations.file(p).is_some())
        .cloned()
        .collect();
    late.sort();
    for path in late {
        let mut lib = module_statements(&path)?;
        let (faces, declaration_marked) = super::declaration::faces_for(
            ast,
            &mut lib,
            st.declarations.file(&path),
            &mut st.closure_paths,
            &mut st.closure_files,
        );
        if !faces.is_empty() {
            st.declared_faces.insert(path.clone(), faces);
        }
        let mut origins = None;
        if let Some(start) = declaration_marked {
            Origins::collect(&mut origins, start, &mut lib[start..]);
        }
        let marked_path = origins.as_ref().map(|_| path.clone());
        let claimed = st.injected_names.entry(path.clone()).or_default();
        let out = st.injections_by_path.entry(path).or_default();
        // a JavaScript module declares no type itself: each one here
        // is its declaration file's
        let mut marked = false;
        for (index, s) in lib.into_iter().enumerate() {
            if let Stmt::ExportDecl {
                inner: Some(mut inner),
                ..
            } = s
                && let Stmt::TypeDecl { name, .. } = &*inner
                && claimed.insert(super::types_lane::type_key(name))
            {
                let origin = origins.as_deref().and_then(|types| types.at(index));
                marked |= optional::carry(origin, inner.as_mut());
                out.push(*inner);
            }
        }
        if marked && let Some(path) = marked_path {
            optional::note_path(&mut st.optional_types, path);
        }
    }
    Ok(())
}

/// The top-level statements of the module at `path`, parsed into an
/// arena of their own: only the names they declare and export are read.
fn module_statements(path: &Path) -> Result<Vec<Stmt>, String> {
    let at = |e: String| format!("import {}: {e}", path.display());
    let text = std::fs::read_to_string(path).map_err(|e| at(e.to_string()))?;
    let dialect = parser::Dialect::of_path(path);
    let tokens = lexer::tokenize_as(&text, false, dialect).map_err(at)?;
    let mut scratch = Ast::default();
    let first = parser::parse_into_as(&text, &tokens, &mut scratch, dialect).map_err(at)?;
    Ok(scratch.stmts.split_off(first))
}
