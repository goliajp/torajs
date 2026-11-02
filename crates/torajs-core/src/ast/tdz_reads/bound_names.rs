//! The names a statement's own subtree binds.

use std::collections::HashSet;

use super::super::Stmt;
use super::super::desugar_with::walk::stmt_children_ref;

/// Every name the statement's own subtree binds — [`super::mark_stmt`]'s
/// walk, asked the opposite question. Fn and class bodies are not
/// entered: a binding inside one cannot shadow anything the walk will
/// mark.
pub(in crate::ast) fn collect_bound_names<'a>(s: &'a Stmt, out: &mut HashSet<&'a str>) {
    match s {
        Stmt::LetDecl { name, .. } | Stmt::UsingDecl { name, .. } => {
            out.insert(name.as_str());
        }
        Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } => {
            out.insert(name.as_str());
        }
        Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. } => {
            out.insert(var_name.as_str());
        }
        Stmt::Try {
            catch_param: Some(p),
            ..
        } => {
            out.insert(p.as_str());
        }
        _ => {}
    }
    for c in stmt_children_ref(s) {
        collect_bound_names(c, out);
    }
}
