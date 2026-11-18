//! Which element stores widen the bindings holding an array, and to what.

use std::collections::HashMap;

use crate::ast::{Ast, Stmt};

fn parse(src: &str) -> Ast {
    let tokens = crate::lexer::tokenize(src).expect("lex");
    let mut ast = crate::parser::parse(src, &tokens).expect("parse");
    crate::ast::lift_arrow_fns(&mut ast);
    ast
}

/// The annotation each top-level declaration is asked to take, by name.
fn asked(src: &str) -> HashMap<String, String> {
    let ast = parse(src);
    let (types, _) = crate::check_entry::collect_types_and_errors(&ast);
    let mut asks = HashMap::new();
    super::extend(&ast, &types, &mut asks, &super::Stores::on(), None);
    (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::LetDecl { name, init, .. } => Some((name.clone(), asks.get(init)?.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn an_any_value_stored_widens_to_any() {
    let a = asked("const v: any = 1;\nconst a = [1, 2];\na[0] = v;\nconsole.log(a[0]);\n");
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
    let a = asked("const v: any = 1;\nconst a: string[] = [\"x\"];\na.push(v);\n");
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
    let a = asked("const v: any = 1;\nconst a = [1, 2];\na.splice(0, 1, v);\na.fill(v);\n");
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
}

#[test]
fn every_holder_of_the_array_widens() {
    let a = asked("const v: any = 1;\nconst a = [1];\nconst b = a;\nb.unshift(v);\n");
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
    assert_eq!(a.get("b").map(String::as_str), Some("any[]"));
}

#[test]
fn a_typed_store_or_an_array_made_elsewhere_widens_nothing() {
    assert!(asked("const a = [1, 2];\na[0] = 3;\na.push(4);\n").is_empty());
    assert!(asked("const s = [1];\nconst v: any = 2;\ns.push(1);\nconst t = s;\n").is_empty());
    let a = asked(
        "function mk(): number[] { return [1]; }\nconst v: any = 1;\nconst a = mk();\n\
         a.push(v);\n",
    );
    assert!(a.is_empty(), "{a:?}");
}

#[test]
fn a_nullish_store_widens_only_an_unannotated_array() {
    let a = asked("const a = [true];\na[1] = null;\n");
    assert_eq!(a.get("a").map(String::as_str), Some("__nullish(boolean)[]"));
    assert!(asked("const a = [1];\na[1] = undefined;\n").is_empty());
}

#[test]
fn a_spread_of_any_values_widens() {
    let a = asked("const xs: any[] = [\"a\"];\nconst a = [1, 2];\na.push(...xs);\n");
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
    let a = asked("const xs: any[] = [\"a\"];\nconst b = [1, 2];\nb.splice(0, 1, ...xs);\n");
    assert_eq!(a.get("b").map(String::as_str), Some("any[]"));
    assert!(asked("const xs = [3];\nconst a = [1, 2];\na.push(...xs);\n").is_empty());
}

#[test]
fn an_array_a_literal_spreads_keeps_its_lane() {
    let a =
        asked("const v: any = 1;\nconst a = [1, 2];\na.push(v);\nconst c: number[] = [...a];\n");
    assert!(a.is_empty(), "{a:?}");
}

#[test]
fn an_array_a_spread_reads_through_a_copy_keeps_its_lane() {
    let pre = "const v: any = 1;\nconst a = [1, 2];\na.push(v);\n";
    for tail in [
        "const c: number[] = [...a.slice()];\n",
        "const c: number[] = [...a.map((x) => x)];\n",
        "const e = a.concat();\nconst c: number[] = [...e];\n",
    ] {
        let a = asked(&format!("{pre}{tail}"));
        assert!(a.is_empty(), "{tail}: {a:?}");
    }
    // a rest parameter binds the values as passed
    let a = asked(&format!(
        "{pre}function f(...xs: number[]) {{\n  return xs.length;\n}}\nf(...a);\n"
    ));
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
}

#[test]
fn an_any_value_stored_into_an_inferred_object_array_widens_to_any() {
    let a = asked("const v: any = 1;\nconst a = [{ x: 1 }];\na[0] = v;\n");
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
    let src = "const v: any = 1;\nconst a = [{ x: 1, y: \"s\" }];\na[1] = v;\n\
               const b: { x: number }[] = [{ x: 1 }];\nb[0] = v;\n";
    let a = asked(src);
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
    // an annotated array keeps its lane: the store casts into the
    // element type the annotation names
    assert_eq!(a.get("b"), None);
    assert!(asked("const a = [{ x: 1 }];\na[0] = { x: 2 };\na[1] = null;\n").is_empty());
}

#[test]
fn values_of_one_scalar_kind_stored_into_an_array_of_nullish_alone_keep_a_typed_lane() {
    let a = asked("const a = [null];\na.push(1);\na[2] = 3;\n");
    assert_eq!(a.get("a").map(String::as_str), Some("__nullish(number)[]"));
    let a = asked("let s = [undefined, undefined];\ns.fill(\"y\");\n");
    assert_eq!(a.get("s").map(String::as_str), Some("__nullish(string)[]"));
    assert!(asked("const a = [undefined];\na[1] = undefined;\na.push(null);\n").is_empty());
}

#[test]
fn other_values_stored_into_an_array_of_nullish_alone_widen_to_any() {
    let src = "let f = [undefined, undefined];\nf[0] = function () { return 1; };\n";
    assert_eq!(asked(src).get("f").map(String::as_str), Some("any[]"));
    let a = asked("const a = [null];\na.push(1, \"two\");\n");
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
    let a = asked("const a = [null];\na.push(1, true);\n");
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
    let a = asked("const a = [null];\na[0] = { k: 1 };\n");
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
    let a = asked("const v: any = 1;\nconst a = [null];\na.push(v);\n");
    assert_eq!(a.get("a").map(String::as_str), Some("any[]"));
}

#[test]
fn a_borrowed_array_method_stores_into_its_receiver() {
    let src = "let f = [undefined];\nArray.prototype.push.call(f, function () { return 1; });\n";
    assert_eq!(asked(src).get("f").map(String::as_str), Some("any[]"));
    let a = asked("const a = [null];\nArray.prototype.unshift.call(a, 2);\n");
    assert_eq!(a.get("a").map(String::as_str), Some("__nullish(number)[]"));
    assert!(asked("const a = [null];\nArray.prototype.slice.call(a, 1);\n").is_empty());
}

#[test]
fn every_spelling_of_a_borrowed_method_stores_into_its_receiver() {
    let fun = "const g = () => 7;\n";
    for call in [
        "Array.prototype.push.apply(f, [g]);",
        "[].push.call(f, g);",
        "[].push.apply(f, [g]);",
        "Reflect.apply(Array.prototype.push, f, [g]);",
        "Array.prototype.unshift.apply(f, [g]);",
        "Array.prototype.splice.apply(f, [0, 0, g]);",
        "const push = Array.prototype.push;\npush.call(f, g);",
        "const push = Array.prototype.push;\npush.apply(f, [g]);",
        "const push = [].push;\nReflect.apply(push, f, [g]);",
    ] {
        let a = asked(&format!("{fun}const f = [undefined];\n{call}\n"));
        assert_eq!(a.get("f").map(String::as_str), Some("any[]"), "{call}");
    }
    let a = asked("const f = [undefined];\nReflect.apply(Array.prototype.push, f, [1, 2]);\n");
    assert_eq!(a.get("f").map(String::as_str), Some("__nullish(number)[]"));
}

#[test]
fn an_apply_list_not_written_out_stores_each_of_its_elements() {
    let a = asked("const xs = [1, 2];\nconst f = [undefined];\n[].push.apply(f, xs);\n");
    assert_eq!(a.get("f").map(String::as_str), Some("__nullish(number)[]"));
    let a = asked("const xs: any = [1];\nconst f = [undefined];\n[].push.apply(f, xs);\n");
    assert_eq!(a.get("f").map(String::as_str), Some("any[]"));
    // an absent or nullish list hands nothing (§20.2.3.1 step 3)
    assert!(asked("const f = [undefined];\n[].push.apply(f, null);\n").is_empty());
    assert!(asked("const f = [undefined];\n[].push.apply(f);\n").is_empty());
}

#[test]
fn a_binding_handed_another_function_stores_every_argument() {
    let src = "let m = Array.prototype.fill;\nm = Array.prototype.push;\n\
               const f = [undefined];\nm.call(f, 1, \"two\");\n";
    assert_eq!(asked(src).get("f").map(String::as_str), Some("any[]"));
    // a binding no borrowed method reaches stores nothing
    let src = "const m = (x: number) => x;\nconst f = [undefined];\nm.call(f, 1);\n";
    assert!(asked(src).is_empty());
    assert!(asked("const f = [undefined];\nArray.prototype.slice.apply(f, [1]);\n").is_empty());
}

#[test]
fn a_spread_among_splice_or_fill_arguments_stores_every_argument() {
    // which position a spread value lands in is not written out, so any
    // argument may be a value stored
    let src = "const xs = [0, 0];\nconst f = [undefined];\nf.splice(...xs, \"s\");\n";
    assert_eq!(asked(src).get("f").map(String::as_str), Some("any[]"));
    let src = "const xs = [0, 0];\nconst f = [undefined];\nf.fill(undefined, ...xs);\n";
    assert_eq!(
        asked(src).get("f").map(String::as_str),
        Some("__nullish(number)[]")
    );
    let src = "const xs = [0, 0];\nconst f = [undefined];\n\
               Array.prototype.splice.call(f, ...xs, \"s\");\n";
    assert_eq!(asked(src).get("f").map(String::as_str), Some("any[]"));
    // written out, an index is no value stored
    assert!(asked("const f = [undefined];\nf.splice(0, 1);\nf.fill(undefined, 0);\n").is_empty());
}

#[test]
fn a_nullable_array_list_hands_its_elements() {
    // `null` hands nothing (§20.2.3.1 step 3), an array its elements:
    // numbers, not values of any kind
    let src = "const xs: number[] | null = Math.random() > 2 ? null : [1];\n\
               const f = [undefined];\n[].push.apply(f, xs);\n";
    assert_eq!(
        asked(src).get("f").map(String::as_str),
        Some("__nullish(number)[]")
    );
}

#[test]
fn a_binding_of_fill_alone_stores_its_first_argument() {
    let src = "const fill = Array.prototype.fill;\nconst f = [undefined, undefined];\n\
               fill.call(f, 3, 0, 1);\n";
    assert_eq!(
        asked(src).get("f").map(String::as_str),
        Some("__nullish(number)[]")
    );
    // a binding of the same name in another scope is another binding
    let src = "const fill = Array.prototype.fill;\nconst f = [undefined];\n\
               function h() {\n  let fill = (x: number) => x;\n  return fill;\n}\n\
               fill.call(f, \"s\", 0);\n";
    assert_eq!(
        asked(src).get("f").map(String::as_str),
        Some("__nullish(string)[]")
    );
}
