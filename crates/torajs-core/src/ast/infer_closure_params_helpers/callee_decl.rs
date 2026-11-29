//! The parameter annotations a direct call's callee declares, read off
//! the declaration the callee resolves to rather than off its name.
//!
//! A let bound to an arrow and a function declaration elsewhere can
//! share a name. Keyed by name, `const op = (n, f) => f(n)` inside one
//! function took the positions of a top-level `function op(a, n)`, so
//! the closure argument was typed as the number the top-level function
//! takes there and the call answered NaN.

use std::collections::HashMap;

use crate::ast::infer_closure_lets::lifted_closure_name;
use crate::ast::{Ast, Expr, ExprId};

type Anns = HashMap<String, Vec<Option<String>>>;
type TypeParams = HashMap<String, Vec<String>>;

/// Positional param annotations by callee: by function declaration
/// name, and for a call whose callee is a let bound to an arrow, the
/// lifted arrow's own (its leading synthetic params shifted off), keyed
/// by the callee's name so a lookup reads both the same way.
pub(in crate::ast) struct PosAnns {
    by_name: Anns,
    by_call: HashMap<ExprId, (Anns, TypeParams)>,
}

impl PosAnns {
    pub(in crate::ast) fn new(ast: &Ast, by_name: Anns, type_params: &TypeParams) -> Self {
        let mut by_call = HashMap::new();
        let aliases = crate::ast_closure_param_tag_collect::closure_let_aliases(ast);
        let calls = alias_calls(ast, |n| aliases.contains_key(n));
        // the program is resolved only once an arrow-bound let is called
        // with an argument this pass types
        if calls.is_empty() {
            return PosAnns { by_name, by_call };
        }
        let scopes = crate::ast_closure_param_tag::slot_bind::resolve(ast);
        for (call, callee, name) in calls {
            let Some((lifted, shift)) = scopes.lifted_let(callee) else {
                continue;
            };
            let Some(pos) = by_name.get(lifted) else {
                continue;
            };
            let anns = HashMap::from([(name.clone(), pos.iter().skip(shift).cloned().collect())]);
            let tps = type_params.get(lifted).cloned();
            let tps = tps.map(|tp| (name, tp)).into_iter().collect();
            by_call.insert(call, (anns, tps));
        }
        PosAnns { by_name, by_call }
    }

    /// The annotation tables a call reads its callee's positions from.
    pub(in crate::ast) fn at<'a>(
        &'a self,
        call: ExprId,
        type_params: &'a TypeParams,
    ) -> (&'a Anns, &'a TypeParams) {
        match self.by_call.get(&call) {
            Some((anns, tps)) => (anns, tps),
            None => (&self.by_name, type_params),
        }
    }
}

/// The calls through a name `is_alias` accepts that pass a lifted
/// closure or a container literal: `(call, callee, name)`.
fn alias_calls(ast: &Ast, is_alias: impl Fn(&str) -> bool) -> Vec<(ExprId, ExprId, String)> {
    let typed_arg = |a: &ExprId| {
        lifted_closure_name(ast, *a).is_some()
            || matches!(ast.get_expr(*a), Expr::Array(_) | Expr::ObjectLit { .. })
    };
    let calls = ast.exprs.iter().enumerate();
    let calls = calls.filter_map(|(i, e)| match e {
        Expr::Call { callee, args } if args.iter().any(typed_arg) => match ast.get_expr(*callee) {
            Expr::Ident(n) if is_alias(n) => Some((ExprId(i as u32), *callee, n.clone())),
            _ => None,
        },
        _ => None,
    });
    calls.collect()
}
