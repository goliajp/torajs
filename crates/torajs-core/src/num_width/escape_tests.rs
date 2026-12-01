use super::super::{SlotKey, analyze};
use crate::{lexer, parser};
use std::collections::HashMap;

fn escaped(src: &str, names: &[&str]) -> Vec<bool> {
    let tokens = lexer::tokenize(src).expect("lex");
    let ast = parser::parse(src, &tokens).expect("parse");
    let t = analyze(
        &ast,
        &HashMap::default(),
        &HashMap::default(),
        &HashMap::default(),
        &HashMap::default(),
    );
    names
        .iter()
        .map(|n| t.slot_escapes_any(&SlotKey::Global((*n).into())))
        .collect()
}

#[test]
fn cast_operand_escapes_and_bystander_does_not() {
    let src =
        "const c: number[] = [1];\nconst d: number[] = [2];\n(c as any).push(\"s\");\nd.push(3);";
    assert_eq!(escaped(src, &["c", "d"]), [true, false]);
}

#[test]
fn double_cast_and_unknown_cast_escape() {
    let src = "const c: number[] = [1];\nconst d: number[] = [2];\n(c as unknown as any).push(1);\nconsole.log(d as unknown);";
    assert_eq!(escaped(src, &["c", "d"]), [true, true]);
}

#[test]
fn cast_back_to_typed_does_not_escape() {
    let src = "const xs: number[] = [1];\nconst ys = xs as unknown as number[];\nys.push(2);\nconst zs: number[] = [3];\n(zs as any as number[]).push(4);";
    assert_eq!(escaped(src, &["xs", "zs"]), [false, false]);
}

#[test]
fn struct_target_cast_escapes_its_any_fields() {
    let src = "interface B { v: any; w: number[] }\nconst o = { v: [1], w: [2] };\n(o as B).v.push(3);\nconst p = { u: [4] };\n(p as { u: any }).u.push(5);";
    let tokens = lexer::tokenize(src).expect("lex");
    let ast = parser::parse(src, &tokens).expect("parse");
    let t = analyze(
        &ast,
        &HashMap::default(),
        &HashMap::default(),
        &HashMap::default(),
        &HashMap::default(),
    );
    let field = |o: &str, f: &str| {
        t.slot_escapes_any(&SlotKey::Field(
            Box::new(SlotKey::Global(o.into())),
            f.into(),
        ))
    };
    assert_eq!(
        [field("o", "v"), field("o", "w"), field("p", "u")],
        [true, false, true]
    );
}

#[test]
fn any_field_past_the_nesting_cap_still_escapes() {
    let mut src = String::new();
    for i in 1..=8 {
        src.push_str(&format!("type T{i} = {{ a: T{} }};\n", i + 1));
    }
    src.push_str("type T9 = { v: any };\nconst c: number[] = [1];\n");
    src.push_str("const t: T1 = { a: { a: { a: { a: { a: { a: { a: { a: { v: c } } } } } } } } };");
    assert_eq!(escaped(&src, &["c"]), [true]);
}

#[test]
fn generic_struct_any_field_escapes() {
    let src = "interface Box<T> { v: any; t: T }\nconst c: number[] = [1];\nconst b: Box<number> = { v: c, t: 1 };";
    assert_eq!(escaped(src, &["c"]), [true]);
}

#[test]
fn written_union_array_params_escape() {
    let src = "function f(xs: (string | number)[]) { xs.push(\"s\") }\nfunction g(xs: (string | number)[] | any[]) { xs.push(1) }\nfunction h(xs: (string | number)[] | undefined) { xs!.push(1) }\nfunction r(xs: (string | number)[]) { return xs.length }\nconst a: number[] = [1];\nconst b: string[] = [\"x\"];\nconst c: number[] = [2];\nconst d: number[] = [3];\nf(a); g(b); h(c); r(d);";
    assert_eq!(
        escaped(src, &["a", "b", "c", "d"]),
        [true, true, true, false]
    );
}

#[test]
fn typed_cast_does_not_escape() {
    let src = "const c: number[] = [1];\nconst e = c as number[];\ne.push(2);";
    assert_eq!(escaped(src, &["c"]), [false]);
}

#[test]
fn any_field_of_named_and_inline_types_escapes() {
    let src = "interface B { v: any; n: number[] }\nconst c: number[] = [1];\nconst m: number[] = [2];\nconst b: B = { v: c, n: m };\nconst d: number[] = [3];\nconst o: { w: any } = { w: d };";
    assert_eq!(escaped(src, &["c", "m", "d"]), [true, false, true]);
}

#[test]
fn container_held_by_escaped_object_escapes() {
    let src = "const xs: number[] = [1];\nconst ys: number[] = [2];\nconst o = { xs: xs };\nconst p = { ys: ys };\nconst a: any = o;\nconsole.log(p.ys);";
    assert_eq!(escaped(src, &["xs", "ys"]), [true, false]);
}

#[test]
fn value_of_an_optional_number_reaches_its_consumers_as_f64() {
    let src = "function t1(x?: number) { return x * 2 }\nfunction t2(o: { a?: number }) { return o.a * 2 }\nfunction t3(x: number) { return x * 2 }\nconsole.log(t1(), t2({}), t3(1));";
    let tokens = lexer::tokenize(src).expect("lex");
    let ast = parser::parse(src, &tokens).expect("parse");
    let t = analyze(
        &ast,
        &HashMap::default(),
        &HashMap::default(),
        &HashMap::default(),
        &HashMap::default(),
    );
    let ret = |f: &str| t.slot_is_f64(&SlotKey::Ret(f.into()));
    assert_eq!([ret("t1"), ret("t2"), ret("t3")], [true, true, false]);
}
