use crate::ast::{Ast, Expr};
use crate::lexer::tokenize;
use crate::parser::parse;

fn renamed(src: &str) -> Ast {
    let tokens = tokenize(src).expect("tokenize");
    let mut ast = parse(src, &tokens).expect("parse");
    super::rename_builtin_shadows(&mut ast);
    ast
}

/// How many bare reads spell `name`.
fn reads(ast: &Ast, name: &str) -> usize {
    ast.exprs
        .iter()
        .filter(|e| matches!(e, Expr::Ident(n) if n == name))
        .count()
}

#[test]
fn a_top_level_binding_takes_its_references_along() {
    let ast = renamed("const String = (v: any): any => v; console.log(String(7));");
    assert_eq!(reads(&ast, "String"), 0);
    assert_eq!(reads(&ast, "String_bs0"), 1);
    assert_eq!(ast.renamed_binding_display["String_bs0"], "String");
}

#[test]
fn a_block_binding_leaves_the_global_reads_outside_it() {
    let ast = renamed("{ const Number = (v: any): any => v; Number(1); } Number(2);");
    assert_eq!(reads(&ast, "Number"), 1);
    assert_eq!(reads(&ast, "Number_bs0"), 1);
}

#[test]
fn a_parameter_shadows_only_its_function() {
    let ast = renamed("function f(Map: any) { return Map(1); } new Map();");
    assert_eq!(reads(&ast, "Map_bs0"), 1);
    assert!(
        ast.exprs
            .iter()
            .any(|e| matches!(e, Expr::New { class_name, .. } if class_name == "Map"))
    );
}

#[test]
fn a_function_declaration_keeps_its_source_name() {
    let ast = renamed("function parseInt(v: any): any { return v; } parseInt(1);");
    assert_eq!(reads(&ast, "parseInt"), 0);
    assert_eq!(ast.nested_fn_names["parseInt_bs0"], "parseInt");
}

#[test]
fn a_class_declaration_is_left_alone() {
    let ast = renamed("class Error {} new Error();");
    assert!(ast.renamed_binding_display.is_empty());
}

#[test]
fn a_program_binding_no_builtin_name_is_untouched() {
    let ast = renamed("const s = String(1); function f(x: any) { return Number(x); }");
    assert!(ast.renamed_binding_display.is_empty());
    assert_eq!(reads(&ast, "String"), 1);
    assert_eq!(reads(&ast, "Number"), 1);
}

#[test]
fn a_template_substitution_still_reaches_the_builtin() {
    let ast = renamed("const String = (v: any): any => v; const t = `${1}`; String(2);");
    assert_eq!(reads(&ast, "String_bs0"), 1);
    // the parser's ToString callee of the substitution
    assert_eq!(reads(&ast, "String"), 1);
}

/// How many `new <name>(…)` sites there are.
fn news(ast: &Ast, name: &str) -> usize {
    ast.exprs
        .iter()
        .filter(|e| matches!(e, Expr::New { class_name, .. } if class_name == name))
        .count()
}

#[test]
fn a_destructuring_guard_still_throws_the_builtin() {
    let ast =
        renamed("function f(TypeError: any, o: any) { const { a } = o; return TypeError(a); }");
    // the parser's RequireObjectCoercible throw
    assert_eq!(news(&ast, "TypeError"), 1);
    assert_eq!(reads(&ast, "TypeError_bs0"), 1);
}

#[test]
fn a_namespace_binding_keeps_its_table_row() {
    let src = "const Map: any = {}; console.log(Map);";
    let tokens = tokenize(src).expect("tokenize");
    let mut ast = parse(src, &tokens).expect("parse");
    let row = vec![("a".to_string(), "a".to_string())];
    ast.namespace_bindings.insert("Map".into(), row.clone());
    super::rename_builtin_shadows(&mut ast);
    assert!(!ast.namespace_bindings.contains_key("Map"));
    assert_eq!(ast.namespace_bindings["Map_bs0"], row);
}

#[test]
fn an_async_function_moves_its_kind_along() {
    let ast = renamed("async function parseInt(v: any): Promise<any> { return v; } parseInt(1);");
    assert!(ast.async_fns.contains("parseInt_bs0"));
    assert!(!ast.async_fns.contains("parseInt"));
}

#[test]
fn a_diagnostic_quotes_the_source_name() {
    let ast = renamed("const String = (v: any): any => v; String(1);");
    let msg = "`String_bs0` is not callable here; String_bs01 x_String_bs0";
    assert_eq!(
        ast.source_names_in(msg),
        "`String` is not callable here; String_bs01 x_String_bs0"
    );
}

#[test]
fn the_parser_flags_every_binding_form_and_no_reference() {
    let flagged = |src: &str| {
        let tokens = tokenize(src).expect("tokenize");
        parse(src, &tokens)
            .expect("parse")
            .census
            .binds_builtin_name
    };
    for src in [
        "const String = 1;",
        "let { a: Map } = { a: 1 };",
        "var [Set] = [1];",
        "function parseInt() {}",
        "function f(Number: any) {}",
        "const f = (Array: any) => Array;",
        "class C { m(Error: any) {} constructor(Date: any) {} }",
        "try {} catch (TypeError) {}",
        "for (const Symbol of [1]) {}",
        "import { a as JSON } from \"./x\";",
        "import * as Math from \"./x\";",
        "import { TextEncoder } from \"node:util\";",
        "const { Set = 3 }: any = {};",
        "const f = async Map => Map;",
        "enum Symbol { A }",
        "function* Map() {}",
        "export default function parseInt() {}",
        "const [...Map] = [];",
        "for (var Map in {}) {}",
    ] {
        assert!(flagged(src), "{src}");
    }
    for src in [
        "console.log(String(1), new Map(), Math.max(1), JSON.stringify({}));",
        "const eval2 = 1;",
        "const o = { String: 1 }; o.Map = 2;",
    ] {
        assert!(!flagged(src), "{src}");
    }
}
