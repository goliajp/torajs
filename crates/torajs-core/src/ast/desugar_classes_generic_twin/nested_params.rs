//! The class-typed parameters of the functions nested in a twin's body.
//!
//! The twin runs its body over values of any kind, so a nested function
//! it hands one of its parameters to (`function h(x: P) { return x.get() }
//! return h(a)`) may be handed an object of no class, or an instance of
//! another one. A parameter of class type reads its member calls off the
//! class's own bodies and its fields at the class's offsets, which such
//! an object answers wrongly; spelled `any`, the calls and reads go by
//! name and find the object's own members, an instance of the class
//! included. Only the twin's copy is retyped: the method body itself,
//! where those values are of the class, keeps its types.

use crate::ast::Ast;
use crate::ast::clone_body::BodyCloner;
use crate::ast::expr::{Expr, Param};
use crate::ast::stmt::Stmt;
use crate::ast::type_ann::kw;
use crate::ast::type_ann::nullish::strip_nullish;
use crate::ast_closure_param_tag_retag::push_child_stmts_mut;

/// Retype as `any` every class-typed parameter of a function declared
/// in the cloned `body` or of an arrow among the cloned expressions.
pub(in crate::ast) fn erase_class_params(cloner: &mut BodyCloner<'_>, body: &mut [Stmt]) {
    erase_in_stmts(cloner.ast, body);
    let ids: Vec<crate::ast::ExprId> = cloner.map.values().copied().collect();
    for id in ids {
        let ast = &mut *cloner.ast;
        let Expr::ArrowFn { params, body, .. } = &mut ast.exprs[id.0 as usize] else {
            continue;
        };
        let (mut params, mut body) = (std::mem::take(params), std::mem::take(body));
        erase_params(ast, &mut params);
        erase_in_stmts(ast, &mut body);
        if let Expr::ArrowFn {
            params: p, body: b, ..
        } = &mut ast.exprs[id.0 as usize]
        {
            (*p, *b) = (params, body);
        }
    }
}

fn erase_in_stmts(ast: &Ast, body: &mut [Stmt]) {
    let mut stack: Vec<&mut Stmt> = body.iter_mut().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::FnDecl { params, .. } = s {
            erase_params(ast, params);
        }
        push_child_stmts_mut(s, &mut stack);
    }
}

fn erase_params(ast: &Ast, params: &mut [Param]) {
    for p in params.iter_mut().filter(|p| !p.is_rest) {
        if (p.type_ann.as_deref()).is_some_and(|a| {
            ast.class_parents
                .contains_key(strip_nullish(a.trim()).trim())
        }) {
            p.type_ann = Some(kw::any());
        }
    }
}
