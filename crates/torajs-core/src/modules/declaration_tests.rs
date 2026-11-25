use super::{Declared, by_local, declared, parse_apart};
use crate::ast::{Ast, Stmt};
use crate::{lexer, parser};

fn read_declarations(text: &str) -> Result<Declared, String> {
    declared(parse_apart(text)?.1)
}

fn parse(src: &str, dialect: parser::Dialect) -> Result<Vec<Stmt>, String> {
    let tokens = lexer::tokenize_as(src, false, dialect)?;
    let mut ast = Ast::default();
    let at = parser::parse_into_as(src, &tokens, &mut ast, dialect)?;
    Ok(ast.stmts.drain(at..).collect())
}

fn ambient(s: &Stmt) -> (&str, Option<&str>) {
    let s = match s {
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => inner.as_ref(),
        s => s,
    };
    match s {
        Stmt::AmbientDecl { name, type_ann } => (name, type_ann.as_deref()),
        other => panic!("not an ambient declaration: {other:?}"),
    }
}

#[test]
fn a_declaration_file_declares_without_bodies() {
    let src = "export declare function f(x: number, y?: string, ...r: boolean[]): string;\n\
               declare const n: number\n\
               export function g(a)\n\
               declare function id<T>(x: T): T;\n\
               declare let u;\n";
    let stmts = parse(src, parser::Dialect::Dts).unwrap();
    let decls: Vec<_> = stmts.iter().map(ambient).collect();
    let f = crate::ast::type_ann::fnsig::fn_type_ann(
        "__fn",
        "number|__undef(string)|__rest(boolean[])",
        "string",
    );
    let g = crate::ast::type_ann::fnsig::fn_type_ann("__fn", "any", "any");
    assert_eq!(
        decls,
        [
            ("f", Some(f.as_str())),
            ("n", Some("number")),
            ("g", Some(g.as_str())),
            ("id", None),
            ("u", Some("any")),
        ]
    );
}

#[test]
fn a_module_declaration_is_refused() {
    let err = parse("declare module \"m\" {}\n", parser::Dialect::Dts).unwrap_err();
    assert!(err.contains("`declare module`"), "{err}");
}

#[test]
fn typescript_still_reads_a_signature_as_an_overload() {
    let stmts = parse("function f(x: number): number;\n", parser::Dialect::Ts).unwrap();
    assert!(matches!(stmts.as_slice(), [Stmt::Block(b)] if b.is_empty()));
    // outside a declaration file an ambient declaration is erased
    let stmts = parse("declare function f(): void;\n", parser::Dialect::Ts).unwrap();
    assert!(matches!(stmts.as_slice(), [Stmt::Block(b)] if b.is_empty()));
}

fn fn_ann(params: &str, ret: &str) -> String {
    crate::ast::type_ann::fnsig::fn_type_ann("__fn", params, ret)
}

#[test]
fn a_file_read_in_full_types_its_exports() {
    let src = "export type Opts = { loud: boolean };\n\
               export declare function f(x: number): string;\n\
               declare function g(a: string): void;\n\
               export { g as h };\n\
               export declare const k: number;\n\
               export declare function o(x: number): number;\n\
               export declare function o(x: string): string;\n\
               export declare function s(o: Opts): void;\n\
               declare const hidden: number;\n\
               export {};\n";
    let read = read_declarations(src).unwrap();
    let mut faces = read.faces;
    faces.sort();
    let want = [
        ("f".to_string(), fn_ann("number", "string")),
        ("h".to_string(), fn_ann("string", "void")),
        ("k".to_string(), "number".to_string()),
    ];
    assert_eq!(faces, want);
    assert!(read.types);
}

#[test]
fn a_file_with_what_this_reader_does_not_carry_is_absent() {
    for src in [
        "import type { X } from \"./x\";\nexport declare function f(x: X): void;\n",
        "export declare function f(x: number): void;\nexport default f;\n",
        "export declare function f(x: number): void;\nexport { f as default };\n",
        "export * from \"./x\";\n",
        "export { a } from \"./x\";\n",
        "declare module \"m\" {}\n",
        "declare global {}\n",
        "export declare enum E { A }\n",
        "declare namespace N { const x: number; }\n",
        "export declare namespace N { function f(x: number): void; }\n",
        "export declare class C { m(x: number): void; }\n",
        "declare class C {}\nexport { C };\n",
        "export declare function f(x: number): void;\nexport = f;\n",
        "export declare function f(x: number: void;\n",
    ] {
        assert!(read_declarations(src).is_err(), "{src}");
    }
    assert_eq!(read_declarations("").unwrap(), Declared::default());
}

fn lib(src: &str) -> Vec<Stmt> {
    let tokens = lexer::tokenize(src).unwrap();
    let mut ast = Ast::default();
    let at = parser::parse_into(src, &tokens, &mut ast).unwrap();
    ast.stmts.drain(at..).collect()
}

#[test]
fn a_face_lands_on_the_declaration_its_export_hands_on() {
    let js = lib("export function f(x) { return x; }\n\
                  function scale(x, k) { return x * k; }\n\
                  export { scale as times, scale as mul };\n\
                  export const a = 1, b = 2;\n");
    let num2 = fn_ann("number|number", "number");
    let faces = vec![
        ("f".to_string(), fn_ann("number", "string")),
        ("times".to_string(), num2.clone()),
        ("mul".to_string(), num2.clone()),
        ("b".to_string(), "number".to_string()),
        ("missing".to_string(), "number".to_string()),
    ];
    let mut got: Vec<_> = by_local(&js, faces).into_iter().collect();
    got.sort();
    let want = [
        ("b".to_string(), "number".to_string()),
        ("f".to_string(), fn_ann("number", "string")),
        ("scale".to_string(), num2),
    ];
    assert_eq!(got, want);
    // two faces of one declaration that differ type nothing
    let faces = vec![
        ("times".to_string(), fn_ann("number|number", "number")),
        ("mul".to_string(), fn_ann("string|number", "string")),
    ];
    assert!(by_local(&js, faces).is_empty());
}
