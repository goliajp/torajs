use super::{Declared, by_local, declaration_for, read_declarations};
use crate::ast::{Ast, Stmt};
use crate::{lexer, parser};
use std::path::PathBuf;

/// A fresh directory holding `files` as (relative path, contents),
/// removed again on drop.
struct Disk(PathBuf);

impl Disk {
    fn new(tag: &str, files: &[(&str, &str)]) -> Disk {
        let dir = std::env::temp_dir().join(format!("torajs-dts-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (f, text) in files {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, text).unwrap();
        }
        Disk(dir.canonicalize().unwrap())
    }

    fn declaration(&self, js: &str) -> Option<String> {
        let found = declaration_for(&self.0.join(js))?;
        Some(
            found
                .strip_prefix(&self.0)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
        )
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn package_types_come_before_a_sibling() {
    let disk = Disk::new(
        "types",
        &[
            (
                "p/package.json",
                r#"{"main": "lib/i.js", "types": "t/i.d.ts"}"#,
            ),
            ("p/lib/i.js", ""),
            ("p/lib/i.d.ts", ""),
            ("p/lib/other.js", ""),
            ("p/lib/other.d.ts", ""),
            ("p/t/i.d.ts", ""),
        ],
    );
    assert_eq!(
        disk.declaration("p/lib/i.js").as_deref(),
        Some("p/t/i.d.ts")
    );
    // `types` declares the main entry only
    assert_eq!(
        disk.declaration("p/lib/other.js").as_deref(),
        Some("p/lib/other.d.ts")
    );
}

#[test]
fn a_package_with_exports_falls_back_to_the_sibling() {
    let disk = Disk::new(
        "exports",
        &[
            (
                "p/package.json",
                r#"{"main": "i.js", "types": "t.d.ts", "exports": "./i.js"}"#,
            ),
            ("p/i.js", ""),
            ("p/t.d.ts", ""),
            ("p/i.d.ts", ""),
        ],
    );
    assert_eq!(disk.declaration("p/i.js").as_deref(), Some("p/i.d.ts"));
}

#[test]
fn each_javascript_extension_has_its_own_sibling() {
    let disk = Disk::new(
        "ext",
        &[
            ("a.mjs", ""),
            ("a.d.mts", ""),
            ("a.d.ts", ""),
            ("b.ts", ""),
            ("b.d.ts", ""),
            ("c.js", ""),
        ],
    );
    assert_eq!(disk.declaration("a.mjs").as_deref(), Some("a.d.mts"));
    // a TypeScript module carries its own types
    assert_eq!(disk.declaration("b.ts"), None);
    assert_eq!(disk.declaration("c.js"), None);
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
    let f = crate::type_ann_fnsig::fn_type_ann(
        "__fn",
        "number|__nullable(string)|__rest(boolean[])",
        "string",
    );
    let g = crate::type_ann_fnsig::fn_type_ann("__fn", "any", "any");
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
    assert!(parse("declare function f(): void;\n", parser::Dialect::Ts).is_err());
}

fn fn_ann(params: &str, ret: &str) -> String {
    crate::type_ann_fnsig::fn_type_ann("__fn", params, ret)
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
