//! The names of a dynamic-import candidate the deconflict census cannot
//! rename.

use crate::ast::{Ast, Stmt};
use std::collections::HashSet;

use crate::modules::decl_name;
use crate::modules::deconflict::{
    is_class_decl, rebinds_elsewhere, top_value_decl_name, type_param_shadows,
};
use crate::modules::export_faces::collect_bare_exports;

/// Names the walk-time deconflict census cannot rename when this
/// candidate's section injects: class / type decls (knife C/D scope —
/// `top_value_decl_name` answers None) and Fn/Let decls the lib
/// rebinds elsewhere (the census declines those to keep the blind
/// arena rewrite sound). What the set holds is each decl's INJECTED
/// spelling — a bare-exported decl (`export { a as b }`) injects
/// under its face, and the census mangles on that surface too, so
/// only the same two categories stay un-renamable. A collision on
/// any of these redeclares at walk time, so the caller must DROP.
pub(super) fn unmanglable_names(probe: &Ast) -> HashSet<String> {
    let (bare, _) = collect_bare_exports(&probe.stmts, &HashSet::new(), false);
    let mut out: HashSet<String> = HashSet::new();
    for (i, s) in probe.stmts.iter().enumerate() {
        let inner = match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner,
            other => other,
        };
        let Some(n) = decl_name(inner) else { continue };
        // Knife D — ClassDecl mangles now, so a colliding class no
        // longer forces a DROP; the prediction mirrors the census's
        // extra class decline (a type param spelled like the class).
        let manglable = top_value_decl_name(s).is_some()
            && !rebinds_elsewhere(probe, &probe.stmts, 0, i, &n)
            && !(is_class_decl(s) && type_param_shadows(&probe.stmts, &n));
        if !manglable {
            out.insert(bare.get(&n).cloned().unwrap_or(n));
        }
    }
    out
}
