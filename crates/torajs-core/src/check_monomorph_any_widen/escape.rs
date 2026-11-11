//! The widened clones of a function whose value escapes into `any`.

use std::collections::{HashMap, VecDeque};

use super::{RetFace, WidenTarget, emit_widened_spec, mirror_clone_tables};
use crate::ast::{Ast, ExprId, Stmt};
use crate::check::{Checker, Type};
use crate::check_monomorph::WorkItem;
use crate::ssa_lower_generics_monomorph::Generics;

/// L3b ③ twin of [`super::widen_one`] for the VALUE-escape sites
/// (`Checker::fn_escape_widen_sites`): clone the fn with EVERY
/// TypeVar param widened to plain `any` (suffix `$$anywv`) and
/// retarget the escaping init Ident to the clone through the same
/// `call_retargets` channel the ident lowering already consults for
/// ExprId-keyed renames. Returns false when no site is pending.
pub(super) fn escape_widen_one(
    c: &mut Checker,
    owned_ast: &mut Ast,
    generics: &Generics,
    cache: &mut HashMap<(String, Vec<String>), String>,
    worklist: &mut VecDeque<WorkItem>,
    call_retargets: &mut HashMap<ExprId, String>,
    mono_decls: &mut Vec<Stmt>,
) -> bool {
    let mut pending: Vec<(ExprId, String)> = c
        .fn_escape_widen_sites
        .iter()
        .filter(|(eid, _)| !call_retargets.contains_key(eid))
        .map(|(k, v)| (*k, v.clone()))
        .collect();
    pending.sort_by_key(|(eid, _)| eid.0);
    let Some((init_eid, fn_name)) = pending.into_iter().next() else {
        return false;
    };
    // Widen every TypeVar-typed param (the implicit-generics pass
    // types each unannotated param with its own fresh TypeVar).
    let idxs: Vec<(usize, WidenTarget)> = match c.globals.get(&fn_name) {
        Some(Type::Function(ptys, _)) => ptys
            .iter()
            .enumerate()
            .filter(|(_, t)| matches!(t, Type::TypeVar(_)))
            .map(|(i, _)| (i, WidenTarget::Scalar))
            .collect(),
        _ => Vec::new(),
    };
    let mono_name = format!("{fn_name}$$anywv");
    mirror_clone_tables(owned_ast, &fn_name, &mono_name);
    if !c.globals.contains_key(&mono_name) {
        emit_widened_spec(
            c,
            owned_ast,
            generics,
            cache,
            worklist,
            call_retargets,
            mono_decls,
            &fn_name,
            &mono_name,
            "$$anywv",
            &idxs,
            RetFace::EraseTypeVar,
        );
    }
    call_retargets.insert(init_eid, mono_name);
    true
}
