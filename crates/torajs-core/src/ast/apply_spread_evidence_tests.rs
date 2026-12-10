use super::{ann_is_array, collect_array_evident, evidence_for_spreads};
use crate::ast::Ast;

fn parsed(src: &str) -> Ast {
    let tokens = crate::lexer::tokenize(src).expect("lexes");
    let mut ast = crate::parser::parse(src, &tokens).expect("parses");
    ast.source = src.to_string();
    ast
}

fn evident(src: &str, name: &str) -> bool {
    let ast = parsed(src);
    collect_array_evident(&ast).contains(&ast, name)
}

#[test]
fn the_outermost_type_decides() {
    for a in [
        "number[]",
        "readonly number[]",
        "(A | B)[]",
        "__union(number|string)[]",
        "Map<string|number>[]",
        "__inlobj(a:number|b:number)[]",
        "number[][]",
        "Array<number>",
        "Array<number|string>",
        "ReadonlyArray<T>",
        "Array<number>[]",
    ] {
        assert!(ann_is_array(a), "{a}");
    }
    for a in [
        "any",
        "[]",
        "() => number[]",
        "__fn()->(number[])",
        "__undef(number[])",
        "__undef(Array<number>)",
        "number[] | undefined",
        "Array<number> | undefined",
        "Array<A>|Array<B>",
        "A & B[]",
        "Array<number>.x",
        "Set<number>",
    ] {
        assert!(!ann_is_array(a), "{a}");
    }
}

#[test]
fn a_parsed_tuple_or_element_union_is_an_array() {
    assert!(evident("let t: [number, string] = g();", "t"));
    assert!(evident("let u: (number | string)[] = g();", "u"));
    assert!(!evident("let f: () => number[] = g();", "f"));
    assert!(!evident("let n: number[] | undefined = g();", "n"));
    assert!(!evident("let m: Array<number> | undefined = g();", "m"));
}

#[test]
fn an_initializer_holds_only_while_nothing_writes_the_name() {
    assert!(evident("let a = [1, 2];", "a"));
    assert!(evident("const s: any = [1, 2];", "s"));
    assert!(evident("let n: number[] | undefined = [1];", "n"));
    assert!(!evident("let a = [1, 2]; a = g();", "a"));
    assert!(!evident("let s: any = [1, 2]; s = g();", "s"));
    assert!(!evident("let a: any = [1]; a += 1;", "a"));
    assert!(!evident("let a: any = [1]; a++;", "a"));
    assert!(!evident("let a: any = [1]; [a] = g();", "a"));
    assert!(!evident("let a: any = [1]; for (a of g()) {}", "a"));
    assert!(!evident("let a: any = [1]; function h() { a = 1; }", "a"));
}

#[test]
fn an_annotated_array_survives_its_writes() {
    assert!(evident("let a: number[] = [1]; a = [2, 3];", "a"));
}

#[test]
fn a_doubtful_binding_of_the_name_taints_it() {
    assert!(!evident("let a = [1]; function f() { let a = g(); }", "a"));
    assert!(!evident("let a = [1]; function a2(a) {}", "a"));
    assert!(!evident(
        "function a() {} function f() { let a = [1]; }",
        "a"
    ));
    assert!(!evident(
        "import { a } from \"./m\"; function f() { let a = [1]; }",
        "a"
    ));
    assert!(!evident(
        "import { x as a } from \"./m\"; function f() { let a = [1]; }",
        "a"
    ));
    assert!(!evident(
        "import * as a from \"./m\"; function f() { const a: number[] = []; }",
        "a"
    ));
}

#[test]
fn a_declared_binding_mixed_with_an_initializer_one_needs_no_write() {
    let src = "function f(a: number[]) {} function g() { let a = [1]; }";
    assert!(evident(src, "a"));
    let written = "function f(a: number[]) {} function g() { let a = [1]; a = [2]; }";
    assert!(!evident(written, "a"));
}

#[test]
fn the_write_scan_waits_for_an_initializer_question() {
    let ast = parsed("let a = [1]; const b: number[] = []; a = g();");
    let ev = collect_array_evident(&ast);
    assert!(ev.contains(&ast, "b"));
    assert!(ev.written.get().is_none());
    assert!(!ev.contains(&ast, "a"));
    assert!(ev.written.get().is_some());
}

#[test]
fn evidence_for_spreads_is_empty_without_a_spread() {
    let ast = parsed(
        "const xs: number[] = [1, 2]\nfunction f(a: number[]) { return a.length }\nconsole.log(f(xs))\n",
    );
    assert!(collect_array_evident(&ast).contains(&ast, "xs"));
    assert!(!evidence_for_spreads(&ast).contains(&ast, "xs"));
    let ast = parsed(
        "const xs: number[] = [1, 2]\nfunction f(a: number, b: number) { return a + b }\nconsole.log(f(...xs))\n",
    );
    assert!(evidence_for_spreads(&ast).contains(&ast, "xs"));
}
