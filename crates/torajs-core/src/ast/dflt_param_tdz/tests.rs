use super::walk;
use crate::ast::Ast;

fn parsed(src: &str) -> Ast {
    let tokens = crate::lexer::tokenize(src).expect("lex");
    crate::parser::parse(src, &tokens).expect("parse")
}

#[test]
fn a_program_without_parameter_defaults_is_not_walked() {
    let mut ast = parsed(
        "function outer(n: number, m?: number) {\n\
         \x20 function inner(k: number) { return k + n; }\n\
         \x20 const g = (x: number, y?: string) => x;\n\
         \x20 let { p = 2 } = { p: 1 };\n\
         \x20 let [q = 3] = [n];\n\
         \x20 return inner(g(p + q));\n\
         }\n\
         function pat({ a = 1 }: { a?: number }) { return a; }\n\
         class C { m(z: number) { return z; } }\n\
         console.log(outer(1), pat({}), new C().m(2));\n",
    );
    assert!(!ast.has_param_default);
    assert_eq!(walk(&mut ast), 0);
}

#[test]
fn a_nested_parameter_default_is_walked() {
    let mut ast = parsed(
        "function outer() {\n\
         \x20 function inner(a = b, b = 1) { return a; }\n\
         \x20 return inner();\n\
         }\n\
         console.log(outer());\n",
    );
    assert!(ast.has_param_default);
    assert!(walk(&mut ast) >= 2);
}
