//! The entry's own export faces.

use std::path::Path;

use crate::ast::{Ast, Expr, Stmt};

use super::ENTRY_DEFAULT;
use crate::modules::{is_builtin_module_source, resolve_path};

/// The entry's own export faces, in source order: exported name → the
/// entry's own local binding. Its `export default <expr>` has no
/// binding of its own, so it becomes one here (`__nsdefault_entry`,
/// evaluated in place). An `export … from "./self"` clause naming one
/// of these faces is one more face of the same binding; a clause
/// forwarding from elsewhere is not the entry's own and is left out.
/// `fn_defaults`: whether a default that is a function or class
/// definition is claimed too — the namespace lane reads it after
/// the definition ran, but a named self-import of it is hoisted
/// (`f()` ahead of the `export default function`), which a binding
/// evaluated in place cannot give; that lane leaves it out.
pub(super) fn entry_own_faces(
    ast: &mut Ast,
    entry_path: &Path,
    fn_defaults: bool,
    conditions: &[&str],
) -> Result<Vec<(String, String)>, String> {
    let definition_default = ast.stmts.iter().any(|s| match s {
        Stmt::ExportDecl {
            inner: None,
            default_expr: Some(eid),
            ..
        } => {
            matches!(ast.get_expr(*eid), Expr::ArrowFn { .. })
                || matches!(ast.get_expr(*eid), Expr::Ident(n) if n.starts_with("__ClassExpr_"))
        }
        _ => false,
    });
    let claim_default = fn_defaults || !definition_default;
    let mut own: Vec<(String, String)> = Vec::new();
    for s in ast.stmts.iter_mut() {
        match s {
            Stmt::ExportDecl { inner: Some(d), .. } => {
                if let Some(n) = crate::modules::inject_export::decl_name(d) {
                    own.push((n.clone(), n));
                }
            }
            Stmt::ExportDecl {
                inner: None,
                default_expr: Some(_),
                ..
            } if !claim_default => {}
            Stmt::ExportDecl {
                inner: None,
                default_expr: Some(eid),
                ..
            } => {
                own.push(("default".into(), ENTRY_DEFAULT.into()));
                // `any`: the namespace literal at the program's head
                // reads it as a global cell whatever the initializer
                // (`export default null` has no slot shape to infer)
                *s = Stmt::LetDecl {
                    mutable: false,
                    name: ENTRY_DEFAULT.to_string(),
                    type_ann: Some("any".to_string()),
                    init: *eid,
                    is_var: false,
                };
            }
            Stmt::LetDecl { name, .. } if name == ENTRY_DEFAULT => {
                own.push(("default".into(), ENTRY_DEFAULT.into()));
            }
            Stmt::ExportDecl {
                inner: None,
                named,
                source: None,
                type_only: false,
                ..
            } => {
                for (local, face) in named.iter() {
                    let face = face.as_deref().unwrap_or(local);
                    own.push((face.to_string(), local.clone()));
                }
            }
            _ => {}
        }
    }
    let entry_dir = entry_path.parent().unwrap_or(entry_path);
    let mut at_self: Vec<(String, String)> = Vec::new();
    for s in &ast.stmts {
        let Stmt::ExportDecl {
            inner: None,
            named,
            star: None,
            source: Some(source),
            ..
        } = s
        else {
            continue;
        };
        if is_builtin_module_source(source)
            || resolve_path(entry_dir, source, conditions)? != entry_path
        {
            continue;
        }
        for (orig, face) in named {
            if let Some((_, local)) = own.iter().find(|(f, _)| f == orig) {
                at_self.push((face.as_deref().unwrap_or(orig).to_string(), local.clone()));
            }
        }
    }
    own.extend(at_self);
    Ok(own)
}
