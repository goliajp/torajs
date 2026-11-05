//! A class type parameter's default, for a `new` written without type
//! arguments.
//!
//! TS infers a type argument from the constructor's arguments, then
//! from the type the position expects, and a parameter neither gives a
//! candidate takes its default (spec §4.15.2): `const s = new Stack()`
//! of `class Stack<T = number>` is a `Stack<number>`, while `const s:
//! Stack<string> = new Stack()` is a `Stack<string>`. The defaults,
//! read where the class is declared, are recorded per `new`.

use std::collections::HashMap;

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type, substitute_typevars};
use crate::check_typevar::typevar_appears_in;

/// Binds each of `type_params` that `subst` leaves unbound to its
/// default when the call `eid` is such a `new`. A default naming an
/// earlier parameter reads that parameter's binding.
pub(super) fn bind(
    checker: &Checker,
    ast: &Ast,
    (eid, type_params): (ExprId, &[String]),
    subst: &mut HashMap<String, Type>,
) {
    // written type arguments have their defaults written in already
    let news = &ast.decl_type_params.news;
    let Some(new) = news.get(&eid).filter(|n| n.written == 0) else {
        return;
    };
    for (tp, default) in type_params.iter().zip(&new.defaults) {
        if subst.contains_key(tp) {
            continue;
        }
        let Some(t) = default.as_deref().and_then(|d| {
            crate::check_type_ann::resolve_type_ann_full(
                d,
                &checker.aliases,
                type_params,
                &checker.generic_alias_decls,
            )
        }) else {
            continue;
        };
        let t = substitute_typevars(&t, subst);
        if !type_params.iter().any(|p| typevar_appears_in(&t, p)) {
            subst.insert(tp.clone(), t);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::check::Type;

    /// The type arguments each `new Stack` was instantiated with, in
    /// source order.
    fn stacks(src: &str) -> Vec<Vec<Type>> {
        let src = format!(
            "class Stack<T = number> {{ items: T[] = []; push(x: T): void {{ this.items.push(x); }} }}\n{src}"
        );
        sites(&src, "__new_Stack")
    }

    /// The type arguments each call of `callee` outside a generic body
    /// was instantiated with, in arena order.
    fn sites(src: &str, callee: &str) -> Vec<Vec<Type>> {
        let tokens = crate::lexer::tokenize(src).expect("lex");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        crate::ast::resolve_type_decls(&mut ast).expect("type decls");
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

    #[test]
    fn no_expected_type_takes_the_default() {
        let src = "const a = [new Stack()];\n\
                   const o = { s: new Stack() };\n\
                   const t = Math.random() > 2 ? new Stack() : null;\n";
        assert_eq!(stacks(src), vec![vec![Type::Number]; 3]);
    }

    #[test]
    fn an_expected_type_reaches_the_parts_of_the_value() {
        let src = "const xs: Stack<string>[] = [new Stack()];\n\
                   const c = new Stack() as Stack<string>;\n\
                   const o: { s: Stack<string> } = { s: new Stack() };\n\
                   const t: Stack<string> | null = Math.random() > 2 ? new Stack() : null;\n";
        assert_eq!(stacks(src), vec![vec![Type::String]; 4]);
    }

    #[test]
    fn a_union_member_of_the_class_binds() {
        let src = "class Queue<T> { q: T[] = []; }\n\
                   const s: Stack<string> | Queue<string> = new Stack();\n\
                   const n: Queue<number> | Stack<boolean> | null = new Stack();\n";
        assert_eq!(stacks(src), vec![vec![Type::String], vec![Type::Boolean]]);
    }

    #[test]
    fn an_expected_base_class_binds_through_the_heritage() {
        let src = "class Base<T> { v!: T }\n\
                   class Mid<U> extends Base<U[]> {}\n\
                   class D<T = number> extends Mid<T> {}\n\
                   const b: Base<string[]> = new D();\n\
                   const m: Base<boolean[][]> = new D();\n";
        let arr = |t: Type| Type::Array(Box::new(t));
        let want = vec![vec![Type::String], vec![arr(Type::Boolean)]];
        assert_eq!(sites(src, "__new_D"), want);
    }

    #[test]
    fn an_expected_type_that_names_no_parameter_takes_the_default() {
        let src = "interface Shape { items: unknown }\n\
                   class Other { w = 1; }\n\
                   const s: Stack<string> | Other = new Stack();\n\
                   const o: object = new Stack();\n\
                   const u: unknown = new Stack();\n\
                   function f(): Shape { return new Stack(); }\n\
                   const c = new Stack() as unknown as Other;\n\
                   const w: Other | Stack<boolean> = new Stack();\n";
        let n = || vec![Type::Number];
        let want = vec![vec![Type::String], n(), n(), n(), n(), vec![Type::Boolean]];
        assert_eq!(stacks(src), want);
    }

    #[test]
    fn an_expected_object_type_binds_by_its_members() {
        let src = "interface Holds { items: string[] }\n\
                   const a: { items: boolean[] } = new Stack();\n\
                   const b: Holds = new Stack();\n\
                   const c: { items?: string[][] } | null = new Stack();\n";
        let arr = |t: Type| Type::Array(Box::new(t));
        let want = vec![
            vec![Type::Boolean],
            vec![Type::String],
            vec![arr(Type::String)],
        ];
        assert_eq!(stacks(src), want);
    }

    #[test]
    fn a_nullable_union_binds_through_its_class_member() {
        let src = "class Queue<T> { q: T[] = []; }\n\
                   function f(s: Queue<number> | Stack<string> | null): void {}\n\
                   f(new Stack());\n\
                   let x: Stack<boolean> | Queue<string> | undefined = new Stack();\n";
        assert_eq!(stacks(src), vec![vec![Type::String], vec![Type::Boolean]]);
    }

    #[test]
    fn a_base_reads_the_class_arguments_in_the_callee_parameters() {
        // D's own `X` is mk's `T` here, not mk's `X`
        let src = "class Base<T> { v!: T }\n\
                   class D<X> extends Base<X[]> {}\n\
                   function mk<X, T>(t: T, xs: X[] | null): D<T> { return new D<T>(); }\n\
                   const b: Base<number[]> = mk(1, null);\n";
        assert_eq!(sites(src, "mk"), vec![vec![Type::Any, Type::Number]]);
    }
}
