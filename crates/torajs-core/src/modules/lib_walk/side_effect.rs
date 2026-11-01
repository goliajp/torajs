//! The side-effect-only (`import "./x"`) lane of the lib walk.

use crate::ast::Stmt;
use std::collections::VecDeque;
use std::path::Path;

use super::LibRequest;
use crate::modules::resolve_helpers::{queue_nested_import, queue_side_effect_reexport};
use crate::modules::{WorkItem, decl_name};

/// One statement of a side-effect-only (`import "./x"`) lib walk —
/// the lib's ImportDecls still queue (so transitive loads happen),
/// but every other top-level statement (including bare expressions,
/// console.log, top-level `let`s, classes, and `export`-wrapped
/// decls) injects in source order. Bare named export (`export
/// { a }`, the P13-S4 re-export surface) is still rejected at the
/// side-effect boundary (K.2).
pub(super) fn inject_side_effect_stmt(
    work: &mut VecDeque<WorkItem>,
    target_dir: &Path,
    injections: &mut Vec<Stmt>,
    s: Stmt,
    req: &mut LibRequest<'_>,
) -> Result<(), String> {
    if let Stmt::ImportDecl {
        source,
        named,
        default,
        namespace,
        deferred,
        ..
    } = s
    {
        req.ledger.import_clause(&source, &named, &default);
        queue_nested_import(
            work,
            target_dir,
            &source,
            named,
            default,
            namespace,
            deferred,
            req.conditions,
        )?;
        return Ok(());
    }
    if let Stmt::ExportDecl {
        inner: None,
        star: Some(_),
        source: Some(star_source),
        ..
    } = &s
    {
        // A star re-export binds nothing, but the module it names
        // still has to be evaluated — §16.2.1.5 walks every requested
        // module of the module being evaluated, star clauses included.
        return queue_nested_import(
            work,
            target_dir,
            star_source,
            Vec::new(),
            None,
            None,
            false,
            req.conditions,
        );
    }
    if let Stmt::ExportDecl {
        inner: None,
        star: None,
        source: Some(src),
        named,
        ..
    } = &s
    {
        // `export { … } from "m"` under a side-effect walk exposes no
        // face anyone can see, but m is a requested module
        // (§16.2.2.5) that evaluates, and every name the clause
        // forwards still has to resolve (§16.2.1.6.4 step 9).
        return queue_side_effect_reexport(
            work,
            target_dir,
            named,
            src,
            &mut req.ledger,
            req.conditions,
        );
    }
    let stmt = if let Stmt::ExportDecl {
        inner: Some(boxed), ..
    } = s
    {
        *boxed
    } else if let Stmt::ExportDecl { inner: None, .. } = s {
        // P13-S4b — a side-effect import binds no names, so the
        // export FACE of a bare named export (`export { a }`) has no
        // consumer here; the decls it lists already injected as
        // ordinary top-level statements above. Drop the face.
        return Ok(());
    } else {
        s
    };
    // Whole statements inject in source order, but a DECL an earlier
    // request already materialized (or that a later one will ask for
    // by name) goes through the ledger like every other lane's.
    if let Some(n) = decl_name(&stmt)
        && !req.injected.insert(match stmt {
            Stmt::TypeDecl { .. } => crate::modules::types_lane::type_key(&n),
            _ => n,
        })
    {
        return Ok(());
    }
    // an `import defer` group runs the module's evaluation later
    if decl_name(&stmt).is_none()
        && !matches!(stmt, Stmt::Multi(_))
        && let Some(deferred) = req.deferred.as_deref_mut()
    {
        deferred.push(stmt);
        return Ok(());
    }
    injections.push(stmt);
    Ok(())
}
