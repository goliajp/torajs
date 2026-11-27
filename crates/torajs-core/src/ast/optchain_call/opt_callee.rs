//! `o.m?.(args)` — an optional call whose callee is a member reference.
//!
//! §13.3.9.1 ChainEvaluation for `?.Arguments` takes the this value
//! from the callee's reference, so the call is the member call
//! `o.m(args)` with one extra question: is the value of `o.m` nullish?
//! The node becomes that member call, and `OptChains::callee_calls`
//! records the question for the checker and the lowering. Spelled as a
//! `Call`, every lane keyed on a member call (class methods, builtin
//! methods, the miss value of `at` / `pop` / `find`) answers it as it
//! answers `o.m(args)`.
//!
//! A callee with no receiver (`f?.()`, `g()?.()`) stays an `OptCall`:
//! there is no this value to keep. A callee whose chain reaches an
//! optional link (`a?.b?.()`, `f?.().m?.()`) stays one too: the chain
//! continues through that link, which carries a guard of its own.

use super::{Ast, Expr, ExprId};
use crate::ast::super_collect_prop::SUPER_BASE_MARKER;

pub(super) fn desugar(ast: &mut Ast) {
    for i in 0..ast.exprs.len() {
        let Expr::OptCall { callee, args } = &ast.exprs[i] else {
            continue;
        };
        if !has_receiver(ast, *callee) {
            continue;
        }
        let (callee, args) = (*callee, args.clone());
        ast.exprs[i] = Expr::Call { callee, args };
        ast.optchain.callee_calls.insert(ExprId(i as u32));
    }
}

/// True when `callee`, under its type assertions, is a member read
/// whose chain does not reach an optional link of its own segment.
fn has_receiver(ast: &Ast, callee: ExprId) -> bool {
    let mut e = callee;
    while let Expr::As { expr, .. } = ast.get_expr(e) {
        e = *expr;
    }
    let (Expr::Member { obj, .. } | Expr::Index { obj, .. }) = ast.get_expr(e) else {
        return false;
    };
    // `super.m?.()` is a super-property site with an optional-call
    // kernel of its own
    if matches!(ast.get_expr(*obj), Expr::Ident(n) if n == SUPER_BASE_MARKER) {
        return false;
    }
    loop {
        if ast.optchain.paren.contains(&e) {
            return true;
        }
        e = match ast.get_expr(e) {
            Expr::Member { obj, .. } | Expr::Index { obj, .. } => *obj,
            Expr::As { expr, .. } => *expr,
            Expr::Call { callee, .. } => *callee,
            Expr::OptChain { .. } | Expr::OptIndex { .. } | Expr::OptCall { .. } => return false,
            _ => return true,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `callee?.(1)` over a callee built by `f`.
    fn opt_call(f: impl FnOnce(&mut Ast) -> ExprId) -> (Ast, ExprId) {
        let mut ast = Ast::default();
        let callee = f(&mut ast);
        let one = ast.add_expr(Expr::Number(1.0));
        let call = ast.add_expr(Expr::OptCall {
            callee,
            args: vec![one],
        });
        (ast, call)
    }

    #[test]
    fn a_member_callee_becomes_a_recorded_member_call() {
        let (mut ast, call) = opt_call(|ast| {
            let o = ast.add_expr(Expr::Ident("o".into()));
            ast.add_expr(Expr::Member {
                obj: o,
                name: "m".into(),
            })
        });
        desugar(&mut ast);
        assert!(matches!(ast.get_expr(call), Expr::Call { .. }));
        assert!(ast.optchain.callee_calls.contains(&call));
    }

    #[test]
    fn a_name_callee_stays_an_optional_call() {
        let (mut ast, call) = opt_call(|ast| ast.add_expr(Expr::Ident("f".into())));
        desugar(&mut ast);
        assert!(matches!(ast.get_expr(call), Expr::OptCall { .. }));
        assert!(ast.optchain.callee_calls.is_empty());
    }

    #[test]
    fn a_callee_through_an_optional_link_stays_an_optional_call() {
        let (mut ast, call) = opt_call(|ast| {
            let a = ast.add_expr(Expr::Ident("a".into()));
            ast.add_expr(Expr::OptChain {
                obj: a,
                name: "b".into(),
            })
        });
        desugar(&mut ast);
        assert!(matches!(ast.get_expr(call), Expr::OptCall { .. }));
        assert!(ast.optchain.callee_calls.is_empty());
    }

    #[test]
    fn parentheses_end_the_chain_under_a_member_callee() {
        let (mut ast, call) = opt_call(|ast| {
            let a = ast.add_expr(Expr::Ident("a".into()));
            let link = ast.add_expr(Expr::OptChain {
                obj: a,
                name: "b".into(),
            });
            ast.optchain.paren.insert(link);
            ast.add_expr(Expr::Member {
                obj: link,
                name: "c".into(),
            })
        });
        desugar(&mut ast);
        assert!(ast.optchain.callee_calls.contains(&call));
    }
}
