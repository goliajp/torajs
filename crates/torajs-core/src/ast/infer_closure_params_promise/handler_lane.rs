//! The handler half of the receiver reading: whether a handler takes
//! its value on a typed lane, and the source annotation read lazily.

use super::super::{Ast, Stmt, infer_return_ann};

/// Does the function `name` take its first user parameter on a typed
/// lane: an annotation written on it, other than `any`, `unknown`, a
/// union or a nullable (which take every value on the any lane)?
pub(super) fn typed_lane_handler(ast: &Ast, name: &str) -> bool {
    let Some(params) = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name: n, params, ..
        } if n == name => Some(params),
        _ => None,
    }) else {
        return false;
    };
    let user = params.iter().find(|p| p.name != "__env");
    user.and_then(|p| p.type_ann.as_deref()).is_some_and(|a| {
        !crate::ast::type_ann::kw::is_any_or_unknown(a)
            && !a.contains('|')
            && !crate::ast::type_ann::nullish::is_nullish_marker(a)
    })
}

/// The source's value annotation, read at most once.
pub(super) enum Lazy<F> {
    Ready(Option<String>),
    Later(F),
}

impl<F: FnOnce() -> Option<String>> Lazy<F> {
    pub(super) fn get(self) -> Option<String> {
        match self {
            Lazy::Ready(s) => s,
            Lazy::Later(f) => f(),
        }
    }
}

/// Rerun the return-ann sniff for a lifted closure body with the
/// first user param seeded to `param_inner_ann` — used when the
/// up-front sniff failed only because the param carried no ann.
pub(super) fn sniff_body_with_param_seed(
    ast: &Ast,
    fn_name: &str,
    param_inner_ann: &str,
) -> Option<String> {
    for s in &ast.stmts {
        if let Stmt::FnDecl {
            name, params, body, ..
        } = s
            && name == fn_name
        {
            let mut synth = params.clone();
            let user_start = if synth.first().is_some_and(|p| p.name == "__env") {
                1
            } else {
                0
            };
            if let Some(p) = synth.get_mut(user_start)
                && p.type_ann.is_none()
            {
                p.type_ann = Some(param_inner_ann.to_string());
            }
            return infer_return_ann(&ast.exprs, body, &synth, &std::collections::HashMap::new());
        }
    }
    None
}
