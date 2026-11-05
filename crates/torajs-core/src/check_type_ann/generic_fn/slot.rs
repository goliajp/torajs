//! A function written into a slot of a generic function type: an
//! annotated binding's initializer (`const id: <T>(x: T) => T = x =>
//! 5`) and a call's argument for such a parameter (`apply(x => "s",
//! 3)` of `apply(cb: <T>(x: T) => T, v: number)`).
//!
//! The slot holds one function serving every instantiation, so the
//! function must return what the signature says for a `T` it knows
//! nothing about. Its parameters take the signature's type parameters,
//! and a body whose return reads as a concrete type where the
//! signature returns `T` does not fit; TS refuses the same program
//! (TS2322), and there is no run-time meaning to fall back on. A
//! return the static sniff cannot name is admitted, as before.

use std::collections::HashMap;

use super::{holds, mentions};
use crate::ast::generic_fn_type_params::find;
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};
use crate::check::{Checker, Type};
use crate::check_type_ann::resolve_type_ann_open;

/// The binding initializer `init` against the slot annotated `ann`.
pub(crate) fn check_init(
    checker: &Checker,
    ast: &Ast,
    ann: &str,
    init: ExprId,
) -> Result<(), String> {
    // the cheap tests first: every annotated binding and every argument
    // reaches here, in programs that write no generic function type too
    if ast.generic_fn_type_params.is_empty() || !matches!(ast.get_expr(init), Expr::Closure { .. })
    {
        return Ok(());
    }
    let Some(raw) = generic_fn_ann(ast, ann) else {
        return Ok(());
    };
    let Some(Type::Function(want_params, want_ret)) =
        resolve_type_ann_open(raw, &checker.aliases, &checker.generic_alias_decls)
    else {
        return Ok(());
    };
    let Some((params, body)) = written_fn(ast, init) else {
        return Ok(());
    };
    let params: Vec<Param> = params
        .into_iter()
        .zip(want_params.iter().map(Some).chain(std::iter::repeat(None)))
        .map(|(p, want)| match want {
            Some(Type::TypeVar(g)) if p.type_ann.as_deref().is_none_or(|a| a == "any") => Param {
                type_ann: Some(g.clone()),
                ..p.clone()
            },
            _ => p.clone(),
        })
        .collect();
    let Some(got) = crate::ast::infer_return_ann(&ast.exprs, body, &params, &HashMap::new()) else {
        return Ok(());
    };
    let Some(got_ty) = resolve_type_ann_open(&got, &checker.aliases, &checker.generic_alias_decls)
    else {
        return Ok(());
    };
    if refuses(ast, &want_ret, &got_ty) {
        return Err(format!(
            "type mismatch: a function returning {} does not fit the generic \
             function type returning {}",
            shown(ast, &got_ty),
            shown(ast, &want_ret)
        ));
    }
    Ok(())
}

/// Argument `i` of a call to the function `callee` names, against that
/// parameter's annotation.
pub(crate) fn check_arg(
    checker: &Checker,
    ast: &Ast,
    callee: ExprId,
    (i, arg): (usize, ExprId),
) -> Result<(), String> {
    let (Expr::Closure { .. }, Expr::Ident(name)) = (ast.get_expr(arg), ast.get_expr(callee))
    else {
        return Ok(());
    };
    if ast.generic_fn_type_params.is_empty() {
        return Ok(());
    }
    let Some((_, ann)) = crate::check_type_of_call::fn_face::user_param(ast, name, i) else {
        return Ok(());
    };
    check_init(checker, ast, &ann, arg).map_err(|e| format!("argument {i}: {e}"))
}

/// The generic function type annotation `ann` names: `ann` itself when
/// it spells one, else the one a type alias of that name declares.
fn generic_fn_ann<'a>(ast: &'a Ast, ann: &'a str) -> Option<&'a str> {
    if mentions(ann) {
        return Some(ann);
    }
    ast.stmts.iter().find_map(|s| match s {
        Stmt::TypeDecl {
            name,
            type_params,
            fields,
        } if name == ann && type_params.is_empty() => match fields.as_slice() {
            [(key, alias)] if *key == "__alias__" && mentions(alias) => Some(alias.as_str()),
            _ => None,
        },
        _ => None,
    })
}

/// The written parameters and body of the function expression `init`:
/// past a lifted body's `__env` head and a hidden argv slot, the way
/// `fn_face::user_param` counts a declaration's.
fn written_fn(ast: &Ast, init: ExprId) -> Option<(Vec<&Param>, &[Stmt])> {
    let Expr::Closure { fn_name, .. } = ast.get_expr(init) else {
        return None;
    };
    ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name, params, body, ..
        } if name == fn_name => {
            let user = &params[usize::from(params.first().is_some_and(|p| p.name == "__env"))..];
            let hidden = crate::check_stmt_fn_decl::argv_slot_hidden_in(ast, name, user);
            let user = user
                .iter()
                .filter(|p| !(hidden && p.name == "__torajs_argv"));
            Some((user.collect(), body.as_slice()))
        }
        _ => None,
    })
}

/// Does a return of type `got` fail a signature returning `want`? Only
/// the shapes that cannot fit any `T`: a type that names no type
/// parameter, or another, unconstrained parameter, where the signature
/// returns one. A constrained one may be the other's subtype (`U
/// extends T` returned for `T`), which the record does not resolve, so
/// it is admitted: the check refuses less than TS does on purpose (no
/// constraint is checked), and a function it admits that way runs on
/// the any lane with the semantics the spec gives it.
fn refuses(ast: &Ast, want: &Type, got: &Type) -> bool {
    let record = &ast.generic_fn_type_params;
    match (want, got) {
        (_, Type::Any | Type::Never) => false,
        (Type::Array(w), Type::Array(g)) => refuses(ast, w, g),
        (Type::TypeVar(w), Type::TypeVar(g)) => {
            holds(want) && w != g && !find(record, g).is_some_and(|g| g.constrained)
        }
        (Type::TypeVar(_), g) => holds(want) && !holds(g),
        _ => false,
    }
}

/// `ty` for a diagnostic: each type parameter under its written name.
fn shown(ast: &Ast, ty: &Type) -> String {
    let mut out = format!("{ty:?}");
    for g in &ast.generic_fn_type_params {
        out = out.replace(&format!("TypeVar(\"{}\")", g.minted), &g.name);
    }
    out
}

#[cfg(test)]
mod tests {
    // the pipeline these tests run seeds no closure parameter from its
    // slot, so each closure spells `any` where a program leaves it out
    fn check_src(src: &str) -> Result<(), String> {
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        crate::ast::desugar_classes(&mut ast);
        crate::ast::lift_arrow_fns(&mut ast);
        crate::check::check(&ast).map(|_| ())
    }

    fn refused(src: &str) -> bool {
        check_src(src).is_err_and(|e| e.contains("does not fit the generic function type"))
    }

    #[test]
    fn a_body_returning_a_concrete_type_does_not_fit() {
        assert!(refused("const id: <T>(x: T) => T = (x: any) => 5;"));
        assert!(refused(
            "function apply(cb: <T>(x: T) => T, v: number): number { return cb(v); }\n\
             console.log(apply((x: any) => \"s\", 3));"
        ));
        assert!(refused(
            "type Id = <T>(x: T) => T;\nconst id: Id = (x: any) => \"s\";"
        ));
        assert!(refused(
            "const f: <A, B>(a: A, b: B) => A = (a: any, b: any) => b;"
        ));
        assert!(refused("const f: <T>(x: T) => T[] = (x: any) => [1];"));
    }

    #[test]
    fn a_constrained_parameter_may_stand_for_another() {
        for src in [
            "const f: <T, U extends T>(x: T, u: U) => T = (x: any, u: any) => u;",
            "const f: <T, U extends T>(x: T, u: U) => T[] = (x: any, u: any): any[] => [u];",
        ] {
            if let Err(e) = check_src(src) {
                panic!("{src}: {e}");
            }
        }
        // the subtype runs one way only: `T` does not fit `U extends T`
        assert!(refused(
            "const f: <T, U extends T>(x: T, u: U) => U = (x: any, u: any) => x;"
        ));
        assert!(refused(
            "const f: <T, U>(x: T, u: U) => T[] = (x: any, u: any): any[] => [u];"
        ));
    }

    #[test]
    fn a_diagnostic_names_the_parameter_as_written() {
        let e = check_src("const id: <Elem>(x: Elem) => Elem = (x: any) => 5;").unwrap_err();
        assert!(e.contains("returning Elem"), "{e}");
        assert!(!e.contains("__gT"), "{e}");
    }

    #[test]
    fn a_body_returning_its_parameter_fits() {
        for src in [
            "const id: <T>(x: T) => T = (x: any) => x;",
            "const pick: <T>(a: T, b: T) => T = (a: any, b: any) => (a === b ? a : b);",
            "const f: <T>(x: T) => T[] = (x: any): any[] => [x];",
            "function apply(cb: <T>(x: T) => T, v: number): number { return cb(v); }\n\
             console.log(apply((x: any) => x, 3));",
        ] {
            if let Err(e) = check_src(src) {
                panic!("{src}: {e}");
            }
        }
    }
}
