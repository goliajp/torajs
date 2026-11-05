//! The type a generic call's position expects, for the type parameters
//! no argument binds.
//!
//! `const s: Stack<number> = new Stack()` and `const xs: number[] =
//! mk()` pass nothing that names `T`; TS infers it from the declared
//! type the result flows into (return-type inference against the
//! contextual type), so the call instantiates `Stack<number>` and
//! lays the instance out as the binding's own type. Only a position
//! with no expected type leaves `T` to `unknown`.

use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

/// `checker.type_of(ast, eid)` in a position that expects `expected`.
pub(crate) fn type_of_in(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    expected: &Type,
) -> Result<Type, String> {
    expect(checker, ast, eid, expected);
    checker.type_of(ast, eid)
}

/// `checker.type_of_raw(ast, eid)` in a position that expects `expected`.
pub(crate) fn type_of_raw_in(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    expected: &Type,
) -> Result<Type, String> {
    expect(checker, ast, eid, expected);
    checker.type_of_raw(ast, eid)
}

/// `checker.type_of_raw(ast, eid)` for the initializer of a binding
/// annotated `ann`.
pub(crate) fn type_of_raw_ann(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    ann: &str,
) -> Result<Type, String> {
    expect_ann(checker, ast, eid, ann);
    checker.type_of_raw(ast, eid)
}

/// Records `expected` as the type `eid`'s position asks for, when `eid`
/// calls a generic function.
fn expect(checker: &mut Checker, ast: &Ast, eid: ExprId, expected: &Type) {
    if generic_call(checker, ast, eid) && !names_typevar(expected) {
        checker.call_context.insert(eid, expected.clone());
    }
}

/// [`expect`] with the type an annotation spells.
fn expect_ann(checker: &mut Checker, ast: &Ast, eid: ExprId, ann: &str) {
    if !generic_call(checker, ast, eid) {
        return;
    }
    let resolved = crate::check_type_ann::resolve_type_ann_decl(
        ann,
        &checker.aliases,
        &[],
        &checker.generic_alias_decls,
    );
    if let Some(t) = resolved {
        expect(checker, ast, eid, &t);
    }
}

/// Whether `eid` calls a function by a name [`super::try_match`] infers
/// type arguments for.
fn generic_call(checker: &Checker, ast: &Ast, eid: ExprId) -> bool {
    let Expr::Call { callee, .. } = ast.get_expr(eid) else {
        return false;
    };
    matches!(ast.get_expr(*callee), Expr::Ident(n) if checker.generic_type_params.contains_key(n))
}

/// Binds each of `type_params` that `subst` leaves unbound from the
/// expected type of the call `eid`, unifying it with the return type
/// `ret`. A position whose type does not fit the return type binds
/// nothing; its own assignability check reports the mismatch.
pub(super) fn bind(
    checker: &Checker,
    ast: &Ast,
    (eid, type_params, ret): (ExprId, &[String], &Type),
    subst: &mut HashMap<String, Type>,
) {
    let Some(expected) = checker.call_context.get(&eid) else {
        return;
    };
    // `const s: Stack<number> | null = new Stack()`: the call fills the
    // non-null half
    let expected = match expected {
        Type::Nullable(inner, _) if !matches!(ret, Type::Nullable(_, _)) => inner,
        t => t,
    };
    let mut from_ctx = subst.clone();
    if super::unify_opened(checker, type_params, ret, expected, &mut from_ctx, ast).is_err() {
        return;
    }
    for tp in type_params {
        if !subst.contains_key(tp)
            && let Some(t) = from_ctx.remove(tp)
        {
            subst.insert(tp.clone(), t);
        }
    }
}

/// An expected type spelled in a generic body's own type parameters
/// binds nothing at the template; each instantiation is checked with
/// them substituted.
fn names_typevar(ty: &Type) -> bool {
    match ty {
        Type::TypeVar(_) => true,
        Type::Array(t) | Type::Nullable(t, _) | Type::MapIter(t) | Type::Rest(t) => {
            names_typevar(t)
        }
        Type::Map(k, v) | Type::Dict(k, v) => names_typevar(k) || names_typevar(v),
        Type::Function(args, ret) => args.iter().any(names_typevar) || names_typevar(ret),
        Type::Struct(fields) => fields.iter().any(|(_, t)| names_typevar(t)),
        Type::Union(ts) => ts.iter().any(names_typevar),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use crate::check::Type;

    /// The type arguments each call of `callee` was instantiated with,
    /// in source order.
    fn sites(src: &str, callee: &str) -> Vec<Vec<Type>> {
        let tokens = crate::lexer::tokenize(src).expect("lex");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        crate::ast::desugar_classes(&mut ast);
        crate::ast::lift_arrow_fns(&mut ast);
        let sites = crate::check::check(&ast).expect("check");
        let mut out: Vec<(u32, Vec<Type>)> = (sites.iter())
            .filter(|(_, (n, _))| n == callee)
            .map(|(e, (_, ts))| (e.0, ts.clone()))
            .collect();
        out.sort_by_key(|(e, _)| *e);
        out.into_iter().map(|(_, ts)| ts).collect()
    }

    const STACK: &str =
        "class Stack<T> { items: T[] = []; push(x: T): void { this.items.push(x); } }\n";

    #[test]
    fn declared_binding_binds_the_class_argument() {
        let src = format!("{STACK}const s: Stack<number> = new Stack();\ns.push(1);\n");
        assert_eq!(sites(&src, "__new_Stack"), vec![vec![Type::Number]]);
    }

    #[test]
    fn declared_array_binds_the_element() {
        let src = "function mk<T>(): T[] { return []; }\nconst xs: string[] = mk();\n";
        assert_eq!(sites(src, "mk"), vec![vec![Type::String]]);
    }

    #[test]
    fn return_parameter_and_assignment_positions_bind() {
        let src = format!(
            "{STACK}function f(): Stack<string> {{ return new Stack(); }}\n\
             function g(s: Stack<boolean>): void {{ s.push(true); }}\n\
             g(new Stack());\nlet h: Stack<number> = new Stack();\nh = new Stack();\n"
        );
        let n = || vec![Type::Number];
        let want = vec![vec![Type::String], vec![Type::Boolean], n(), n()];
        assert_eq!(sites(&src, "__new_Stack"), want);
    }

    #[test]
    fn no_expected_type_leaves_unknown() {
        let src = format!("{STACK}const s = new Stack();\ns.push(1);\n");
        assert_eq!(sites(&src, "__new_Stack"), vec![vec![Type::Any]]);
    }

    #[test]
    fn an_argument_binding_wins_over_the_context() {
        let src = "function id<T>(x: T): T[] { return [x]; }\nconst xs: any[] = id(1);\n";
        assert_eq!(sites(src, "id"), vec![vec![Type::Number]]);
    }
}
