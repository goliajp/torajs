//! The ctor twin of a class whose heritage reaches the Error family.
//!
//! An Error-family instance is a fixed-layout struct the Error
//! constructor's kernel writes `message` / `name` / `stack` into at
//! baked offsets, so it has to be ALLOCATED by the root of the chain
//! (§20.5.1.1 step 2 — OrdinaryCreateFromConstructor(newTarget,
//! "%Error.prototype%")), never handed in by the subclass as the plain
//! object the capturing lane pre-allocates. Two shapes follow:
//!
//! - an injected class (`Error`, a NativeError, `DOMException`) has no
//!   user code in its constructor, so its twin is the allocation point
//!   itself: `return Reflect.construct(C, __args, __new_target)`;
//! - a user class reaching one keeps its cloned body (its `new.target`,
//!   virtual calls and fields must run as written), and each `super(…)`
//!   in the clone adopts what the parent's twin answers as `this`
//!   (§13.3.7.1 steps 5–6: the instance is the one the base allocated).

use super::super::ast_def::Ast;
use super::super::expr::{Expr, Param};
use super::super::stmt::Stmt;
use crate::ast::type_ann::kw;

/// Whether `cname`'s twin is the allocation point of an Error-family
/// instance: the class is injected and its chain reaches the family.
pub(super) fn allocates(ast: &Ast, cname: &str) -> bool {
    (ast.injected_error_classes.contains(cname) || ast.injected_source_classes.contains(cname))
        && super::super::inject_builtin_classes::class_reaches_error(ast, cname)
}

/// Whether the `super(…)` sites of `cname`'s cloned twin must adopt the
/// parent twin's answer. A return-override chain's clone already has
/// that shape.
pub(super) fn adopts_answer(ast: &Ast, cname: &str) -> bool {
    !ast.ctor_return_override.contains(cname)
        && super::super::inject_builtin_classes::class_reaches_error(ast, cname)
}

/// `__ctorany_<C>(__this: any, __new_target: any, ...__args: any[]): any
/// { return Reflect.construct(C, __args, __new_target); }` — the
/// receiver the caller hands in is not used: the instance is minted
/// here with newTarget's prototype.
pub(super) fn allocating_twin(ast: &mut Ast, cname: &str) -> Stmt {
    let reflect = ast.add_expr(Expr::Ident("Reflect".into()));
    let callee = ast.add_expr(Expr::Member {
        obj: reflect,
        name: "construct".into(),
    });
    let class = ast.add_expr(Expr::Ident(cname.into()));
    let list = ast.add_expr(Expr::Ident("__args".into()));
    let new_target = ast.add_expr(Expr::Ident("__new_target".into()));
    let call = ast.add_expr(Expr::Call {
        callee,
        args: vec![class, list, new_target],
    });
    let param = |name: &str, is_rest: bool| Param {
        name: name.into(),
        type_ann: Some(if is_rest { kw::ANY_ARRAY } else { kw::ANY }.to_string()),
        default: None,
        is_rest,
    };
    Stmt::FnDecl {
        name: format!("__ctorany_{cname}"),
        type_params: Vec::new(),
        params: vec![
            param("__this", false),
            param("__new_target", false),
            param("__args", true),
        ],
        return_type: Some(kw::any()),
        body: vec![Stmt::Return(Some(call))],
        is_generator: false,
        span: crate::lexer::Span { start: 0, end: 0 },
    }
}

/// `(__sup = <callee>(<args>), <recv> = __torajs_ctor_ret_value(<recv>, __sup,
/// <parent derived>))` — the same pick the return-override chain's
/// super site makes. `<recv>` repeats the form the call's own first
/// argument has in the clone, so whatever later rewrites that receiver
/// reaches the assignment too. The twin's frame already declares
/// `__sup` and answers `__this`.
pub(super) fn adopting_super(
    ast: &mut Ast,
    callee: crate::ast::ExprId,
    args: Vec<crate::ast::ExprId>,
    parent: &str,
) -> Expr {
    let recv = ast.get_expr(args[0]).clone();
    let call = ast.add_expr(Expr::Call { callee, args });
    let slot = ast.add_expr(Expr::Ident("__sup".into()));
    let keep = ast.add_expr(Expr::Assign {
        target: slot,
        value: call,
    });
    let incumbent = ast.add_expr(recv.clone());
    let answer = ast.add_expr(Expr::Ident("__sup".into()));
    let derived = super::super::desugar_classes_ctor_return::is_derived(ast, parent);
    let picked =
        super::super::desugar_classes_ctor_return::pick_call(ast, incumbent, answer, derived);
    let target = ast.add_expr(recv);
    let adopt = ast.add_expr(Expr::Assign {
        target,
        value: picked,
    });
    Expr::Sequence {
        left: keep,
        right: adopt,
    }
}
