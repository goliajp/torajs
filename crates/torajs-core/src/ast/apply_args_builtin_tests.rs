use super::apply_builtin_short_args;
use crate::ast::{Ast, Expr, ExprId};

fn padded(src: &str) -> Ast {
    let tokens = crate::lexer::tokenize(src).expect("lexes");
    let mut ast = crate::parser::parse(src, &tokens).expect("parses");
    ast.source = src.to_string();
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    apply_builtin_short_args(&mut ast);
    ast
}

/// The argument count and recorded written count of every
/// `<ns>.<method>(…)` call in the program.
fn calls(ast: &Ast, ns: &str, method: &str) -> Vec<(usize, Option<usize>)> {
    let mut out = Vec::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        if let Expr::Call { callee, args } = e
            && let Expr::Member { obj, name } = ast.get_expr(*callee)
            && name == method
            && matches!(ast.get_expr(*obj), Expr::Ident(n) if n == ns)
        {
            let written = ast.default_padded_argc.get(&ExprId(i as u32)).copied();
            out.push((args.len(), written));
        }
    }
    out
}

#[test]
fn a_short_call_is_padded_to_the_count_the_builtin_reads() {
    let ast = padded("const o = {};\nconsole.log(Object.freeze(), Reflect.set(o, \"k\"));\n");
    assert_eq!(calls(&ast, "Object", "freeze"), vec![(1, Some(0))]);
    assert_eq!(calls(&ast, "Reflect", "set"), vec![(3, Some(2))]);
    let ast = padded("const o = {};\nconsole.log(Reflect.get(o), Reflect.construct(Object));\n");
    assert_eq!(calls(&ast, "Reflect", "get"), vec![(2, Some(1))]);
    assert_eq!(calls(&ast, "Reflect", "construct"), vec![(2, Some(1))]);
    let ast = padded("const o = {};\nconsole.log(Object.defineProperty(o));\n");
    assert_eq!(calls(&ast, "Object", "defineProperty"), vec![(3, Some(1))]);
}

#[test]
fn a_call_with_enough_arguments_is_left_alone() {
    let ast = padded("const o = {};\nconsole.log(Object.freeze(o), Reflect.get(o, \"k\", o));\n");
    assert_eq!(calls(&ast, "Object", "freeze"), vec![(1, None)]);
    assert_eq!(calls(&ast, "Reflect", "get"), vec![(3, None)]);
    let ast = padded("console.log(Object.keys(), Reflect.has());\n");
    assert_eq!(calls(&ast, "Object", "keys"), vec![(0, None)]);
    assert_eq!(calls(&ast, "Reflect", "has"), vec![(0, None)]);
}

#[test]
fn a_call_carrying_a_spread_is_left_alone() {
    let ast = padded("const xs: any[] = [];\nconsole.log(Object.defineProperty(...xs));\n");
    assert_eq!(calls(&ast, "Object", "defineProperty"), vec![(1, None)]);
}

/// The binding forms a program can give the name, each read where the
/// pass runs.
#[test]
fn a_bound_name_is_not_padded() {
    for src in [
        "const { Object } = { Object: { freeze(x?: any) { return 1; } } };\nconsole.log(Object.freeze());\n",
        "function f({ Object }: any) { return Object.freeze(); }\nconsole.log(f({}));\n",
        "try { throw 1; } catch (Object) { console.log(Object.freeze()); }\n",
        "for (const Object of [1]) { console.log(Object.freeze()); }\n",
        "import { Object } from \"./x\";\nconsole.log(Object.freeze());\n",
        "function g(Object: any) { return Object.freeze(); }\nconsole.log(g({}));\n",
        "var Object: any = 1;\nconsole.log(Object.freeze());\n",
    ] {
        let ast = padded(src);
        assert_eq!(calls(&ast, "Object", "freeze"), vec![(0, None)], "{src}");
    }
}

#[test]
fn a_class_named_after_a_namespace_is_not_padded() {
    // the parser turns a static call on a declared class into its own
    // call shape, so there may be no `Object.freeze` member call left;
    // whichever shape remains, it must carry no pad
    let ast = padded(
        "class Object { static freeze(x?: any) { return 1; } }\nconsole.log(Object.freeze());\n",
    );
    let found = calls(&ast, "Object", "freeze");
    assert!(found.is_empty() || found == vec![(0, None)], "{found:?}");
}

#[test]
fn a_bound_name_leaves_the_other_namespaces_padded() {
    let ast = padded(
        "const JSON = { stringify() { return 1; } };\nconsole.log(JSON.stringify(), Object.freeze());\n",
    );
    assert_eq!(calls(&ast, "JSON", "stringify"), vec![(0, None)]);
    assert_eq!(calls(&ast, "Object", "freeze"), vec![(1, Some(0))]);
}

#[test]
fn a_written_name_is_not_padded() {
    for src in [
        "(Object as any) = 1;\nconsole.log(Object.freeze());\n",
        "Object = { freeze() { return 1; } } as any;\nconsole.log(Object.freeze());\n",
    ] {
        let ast = padded(src);
        assert_eq!(calls(&ast, "Object", "freeze"), vec![(0, None)], "{src}");
    }
}

#[test]
fn an_escaping_global_object_turns_every_name_off() {
    for src in [
        "globalThis.Reflect = 1 as any;\nconsole.log(Object.freeze());\n",
        "const g: any = globalThis;\nconsole.log(Object.freeze());\n",
        "eval(\"1\");\nconsole.log(Object.freeze());\n",
        "let undefined = 1;\nconsole.log(Object.freeze());\n",
    ] {
        let ast = padded(src);
        assert_eq!(calls(&ast, "Object", "freeze"), vec![(0, None)], "{src}");
    }
}

#[test]
fn reading_another_global_property_keeps_the_pad() {
    let ast = padded("console.log(globalThis.Math, Object.freeze());\n");
    assert_eq!(calls(&ast, "Object", "freeze"), vec![(1, Some(0))]);
}

#[test]
fn a_property_write_through_this_turns_that_name_off() {
    let ast = padded(
        "function f() { this.Object = 1; }\nconsole.log(Object.freeze(), JSON.stringify());\n",
    );
    assert_eq!(calls(&ast, "Object", "freeze"), vec![(0, None)]);
    assert_eq!(calls(&ast, "JSON", "stringify"), vec![(1, Some(0))]);
}
