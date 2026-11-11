//! The parameter list and the registered signature of an any-widen
//! clone.

use crate::ast::{Ast, ExprId, Param, Stmt};
use crate::check::{Checker, Type};

use super::{RetFace, WidenTarget};

/// Rewrite each widened parameter's annotation to its target, move the
/// defaults the caller would have run into the body, and answer the
/// parameters the clone takes as `any` with the moved defaults.
pub(super) fn widen_params(
    ast: &mut Ast,
    fn_name: &str,
    (params, body): (&mut [Param], &mut Vec<Stmt>),
    visible: &[usize],
    idxs: &[(usize, WidenTarget)],
) -> (Vec<usize>, Vec<(usize, ExprId)>) {
    for (i, target) in idxs {
        if let Some(&j) = visible.get(*i) {
            params[j].type_ann = Some(target.ann().to_string());
        }
    }
    let mut widened: Vec<usize> = (idxs.iter())
        .filter_map(|(i, _)| visible.get(*i).copied())
        .collect();
    // a widened slot binds a run-time `undefined` as passed, so the
    // defaults the caller would have run move into the body
    let moved =
        crate::check_monomorph::any_fn_param::moved_defaults(ast, fn_name, params, &widened);
    crate::ast::apply_args_materialize::guard_widened_defaults(ast, params, body, &widened, &moved);
    for &(j, _) in &moved {
        if !widened.contains(&j) {
            widened.push(j);
        }
    }
    (widened, moved)
}

/// Register the clone's signature: the original's, with each widened
/// parameter at its target and each moved default's slot `any`.
pub(super) fn register(
    c: &mut Checker,
    (fn_name, mono_name): (&str, &str),
    idxs: &[(usize, WidenTarget)],
    (moved, visible): (&[(usize, ExprId)], &[usize]),
    ret: RetFace,
) {
    let Some(Type::Function(mut spec_ptys, rty)) = c.globals.get(fn_name).cloned() else {
        return;
    };
    for (i, target) in idxs {
        if let Some(t) = spec_ptys.get_mut(*i) {
            *t = target.ty();
        }
    }
    for (j, _) in moved {
        if let Some(t) = (visible.iter().position(|v| v == j)).and_then(|i| spec_ptys.get_mut(i)) {
            *t = Type::Any;
        }
    }
    c.globals.insert(
        mono_name.to_string(),
        Type::Function(spec_ptys, ret.ty(rty)),
    );
}
