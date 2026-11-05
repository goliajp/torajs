//! The type a generic call's position expects, for the type parameters
//! no argument binds.
//!
//! `const s: Stack<number> = new Stack()` and `const xs: number[] =
//! mk()` pass nothing that names `T`; TS infers it from the declared
//! type the result flows into (return-type inference against the
//! contextual type), so the call instantiates `Stack<number>` and
//! lays the instance out as the binding's own type. The expected type
//! reaches the parts of a literal and a conditional that make up the
//! value: `const xs: Stack<string>[] = [new Stack()]` expects a
//! `Stack<string>` of the element. A position with no expected type
//! leaves `T` to the parameter's default, else to `unknown`.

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

/// `checker.type_of(ast, eid)` for the operand of an `as` cast to `ann`.
pub(crate) fn type_of_ann(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    ann: &str,
) -> Result<Type, String> {
    expect_ann(checker, ast, eid, ann);
    checker.type_of(ast, eid)
}

/// Records `expected` as the type `eid`'s position asks for, when `eid`
/// calls a generic function, or passes it on to the part of the value
/// that is one: an array literal's elements, an object literal's
/// properties, a conditional's branches, a comma's last operand.
fn expect(checker: &mut Checker, ast: &Ast, eid: ExprId, expected: &Type) {
    if names_typevar(expected) {
        return;
    }
    let inner = match expected {
        Type::Nullable(t, _) => &**t,
        t => t,
    };
    match (ast.get_expr(eid), inner) {
        (Expr::Array(elems), Type::Array(elem)) => {
            for e in elems {
                expect(checker, ast, *e, elem);
            }
        }
        (Expr::ObjectLit { fields }, Type::Struct(members)) => {
            for (key, e) in fields {
                if let Some((_, t)) = members.iter().find(|(k, _)| k == key) {
                    expect(checker, ast, *e, t);
                }
            }
        }
        (
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            },
            _,
        ) => {
            expect(checker, ast, *then_branch, expected);
            expect(checker, ast, *else_branch, expected);
        }
        (Expr::Sequence { right, .. }, _) => expect(checker, ast, *right, expected),
        _ if generic_call(checker, ast, eid) => {
            checker.call_context.insert(eid, expected.clone());
        }
        _ => {}
    }
}

/// [`expect`] with the type an annotation spells.
fn expect_ann(checker: &mut Checker, ast: &Ast, eid: ExprId, ann: &str) {
    let passes_on = matches!(
        ast.get_expr(eid),
        Expr::Array(_) | Expr::ObjectLit { .. } | Expr::Ternary { .. } | Expr::Sequence { .. }
    );
    if !passes_on && !generic_call(checker, ast, eid) {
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
/// expected type of the call `eid`: the expected type is unified with
/// the return type `ret`, or a base class of `ret` as its heritage
/// spells it; for a class instance, the members of an expected object
/// type are read against the instance's own ([`structural`]), and each
/// member of an expected union is tried on its own as well (`new D()`
/// of `class D<T> extends Base<T>` where a `Base<string> | Other` is
/// expected binds `T` to `string`). Every member is read as the instance
/// or a base of it before any member is read by its shape. A parameter
/// the expected type does not mention gets no candidate here and takes
/// its default.
pub(super) fn bind(
    checker: &Checker,
    ast: &Ast,
    (eid, type_params, ret): (ExprId, &[String], &Type),
    subst: &mut HashMap<String, Type>,
) {
    let Some(expected) = checker.call_context.get(&eid) else {
        return;
    };
    // `const s: Stack<number> | null = new Stack()`: the call fills
    // the non-null half
    let non_null = |t: &'_ Type| -> Type {
        match t {
            Type::Nullable(inner, _) if !matches!(ret, Type::Nullable(_, _)) => (**inner).clone(),
            t => t.clone(),
        }
    };
    // the whole union first: `T` of `mk<T>(): T` expected as a `string |
    // number` is that union; a member alone only for a class instance
    let mut members = vec![non_null(expected)];
    if let (Type::Union(ts), Type::ClassRef(_)) = (&members[0], ret) {
        let ts: Vec<Type> = ts.iter().map(non_null).collect();
        members.extend(ts);
    }
    // every member is tried as the instance's class or a base of it
    // before any member's shape is read: `new Zed()` expected as
    // `Aa<string> | Zed<number>` is a `Zed<number>`, though `Aa<string>`'s
    // `x` would fit `Zed`'s `x` with a `string`
    let bases = heritage::bases(checker, ast, type_params, ret);
    let direct = |member: &Type, subst: &HashMap<String, Type>| {
        let fit = |pattern: &Type| {
            let mut from_ctx = subst.clone();
            let unified =
                super::unify_opened(checker, type_params, pattern, member, &mut from_ctx, ast);
            unified.ok().map(|()| from_ctx)
        };
        fit(ret).or_else(|| bases.iter().find_map(fit))
    };
    for structural in [false, true] {
        for member in &members {
            let found = match structural {
                false => direct(member, subst),
                true => structural::fit(checker, ast, (type_params, ret), member, subst),
            };
            let Some(mut from_ctx) = found else {
                continue;
            };
            for tp in type_params {
                if !subst.contains_key(tp)
                    && let Some(t) = from_ctx.remove(tp)
                {
                    subst.insert(tp.clone(), t);
                }
            }
            if type_params.iter().all(|tp| subst.contains_key(tp)) {
                return;
            }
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

mod heritage;
mod structural;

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
    fn a_union_member_alone_binds_only_a_class_instance() {
        let src = "function mk<T>(): T[] { return []; }\nconst xs: string[] | number[] = mk();\n";
        assert_eq!(sites(src, "mk"), vec![vec![Type::Any]]);
        let src = format!("{STACK}const s: Stack<string> | number[] = new Stack();\n");
        assert_eq!(sites(&src, "__new_Stack"), vec![vec![Type::String]]);
    }

    // the union lists `Aa<string>` first; its shape would give `Zed`'s
    // `T` a `string`
    #[test]
    fn a_member_the_instance_is_wins_over_another_members_shape() {
        let src = "class Aa<U> { x!: U; w: number = 0; }\n\
                   class Zed<T> { x!: T; z: boolean = true; }\n\
                   const v: Aa<string> | Zed<number> = new Zed();\n\
                   function mk<T>(): Zed<T> { return new Zed(); }\n\
                   const m: Zed<number> | Aa<string> = mk();\n";
        let n = || vec![Type::Number];
        // the second is `mk`'s body, instantiated as `mk<number>`
        assert_eq!(sites(src, "__new_Zed"), vec![n(), n()]);
        assert_eq!(sites(src, "mk"), vec![n()]);
        let src = "class Aa<U> { x!: U; w: number = 0; }\n\
                   class Base<T> { x!: T; }\nclass D<T> extends Base<T> { y!: T; }\n\
                   const v: Aa<string> | Base<number> = new D();\n";
        assert_eq!(sites(src, "__new_D"), vec![n()]);
    }

    #[test]
    fn an_argument_binding_wins_over_the_context() {
        let src = "function id<T>(x: T): T[] { return [x]; }\nconst xs: any[] = id(1);\n";
        assert_eq!(sites(src, "id"), vec![vec![Type::Number]]);
    }
}
