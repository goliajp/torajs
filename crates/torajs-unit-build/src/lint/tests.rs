use torajs_core::ssa::{DataGlobal, Module, Type};

use super::*;

fn breaches(src: &str) -> Vec<(Rule, String)> {
    let s = Surface::parse(&[src]).unwrap();
    source(&s).into_iter().map(|v| (v.rule, v.name)).collect()
}

fn one(rule: Rule, name: &str) -> Vec<(Rule, String)> {
    vec![(rule, name.to_string())]
}

#[test]
fn a_fully_typed_surface_passes() {
    let src = "export function f(a: number, b: string = \"x\", c: number = -1, d?: string): number { return a; }\n\
               export class C {\n  x: number = 0;\n  private y = 1;\n  constructor(n: number) {}\n  \
               get v(): number { return 1; }\n  set v(n: number) {}\n  private h(z) {}\n}\n\
               function inner(q) { return q; }\n";
    assert_eq!(breaches(src), Vec::new());
}

#[test]
fn an_exported_function_without_types() {
    assert_eq!(
        breaches("export function f(a): number { return 1; }"),
        one(Rule::Unannotated, "f(a)")
    );
    assert_eq!(
        breaches("export function f(a: number) { return a; }"),
        one(Rule::Unannotated, "f:return")
    );
}

#[test]
fn a_public_member_without_types() {
    let src = "export class C {\n  x = 0;\n  m(a: number) { return a; }\n}";
    assert_eq!(
        breaches(src),
        vec![
            (Rule::Unannotated, "C.m:return".to_string()),
            (Rule::Unannotated, "C.x".to_string()),
        ]
    );
}

#[test]
fn a_generator_export() {
    let src = "export function* g(): Generator<number> { yield 1; }";
    assert_eq!(breaches(src), one(Rule::Generator, "g"));
    let src = "export class C {\n  *g(): Generator<number> { yield 1; }\n}";
    assert_eq!(breaches(src), one(Rule::Generator, "C.g"));
}

#[test]
fn an_async_export() {
    let src = "export async function a(): Promise<number> { return 1; }";
    assert_eq!(breaches(src), one(Rule::Async, "a"));
    let src = "export class C {\n  async m(): Promise<number> { return 1; }\n}";
    assert_eq!(breaches(src), one(Rule::Async, "C.m"));
}

#[test]
fn a_top_level_await() {
    let src = "const p: Promise<number> = Promise.resolve(1);\nawait p;\n";
    assert_eq!(breaches(src), one(Rule::TopLevelAwait, ""));
}

#[test]
fn a_default_that_is_no_literal() {
    let src = "const D: number = 3;\nexport function f(a: number = D): number { return a; }";
    assert_eq!(breaches(src), one(Rule::Default, "f(a)"));
}

#[test]
fn an_exported_const_without_its_data_global() {
    let s = Surface::parse(&["export const K: number = 1;\nexport const M: number = 2;"]).unwrap();
    let mut module = Module::default();
    module.data_globals.push(DataGlobal {
        kind: torajs_core::ssa::DataGlobalKind::Binding,
        name: "M".into(),
        ty: Type::F64,
    });
    let v = super::module(&s, &module);
    let names: Vec<(Rule, &str)> = v.iter().map(|v| (v.rule, v.name.as_str())).collect();
    assert_eq!(names, [(Rule::ConstNotData, "K")]);
}

#[test]
fn places_count_lines_within_each_piece() {
    let s = Surface::parse(&["let a = 1;\n", "\nexport function f(x): void {}\n"]).unwrap();
    let v = source(&s);
    assert_eq!(v.len(), 1);
    let at = v[0].at.unwrap();
    assert_eq!((at.piece, at.line), (2, 2));
}

#[test]
fn a_type_parameter_in_an_exported_face() {
    let src = "export class C<T> { m(x: T): void {} }";
    assert_eq!(breaches(src), one(Rule::TypeParamInFace, "C.m(x)"));
    let src = "export class C<T> {\n  v: Array<T>;\n  constructor(n: number) { this.v = []; }\n  \
               get(): T | undefined { return undefined; }\n  private h(y: T): void {}\n}";
    assert_eq!(
        breaches(src),
        vec![
            (Rule::TypeParamInFace, "C.v".to_string()),
            (Rule::TypeParamInFace, "C.get:return".to_string()),
        ]
    );
    let src = "export class C<T> { m(x: Text): void {} }";
    assert_eq!(breaches(src), Vec::new());
}

#[test]
fn a_generic_export_with_no_type_parameter_in_a_face_is_single_instance() {
    let single = |src: &str| single_instance(&Surface::parse(&[src]).unwrap());
    let src = "export class C<T> {\n  n: number = 0;\n  m(x: any): void {}\n  \
               private h(y: T): void {}\n}\n\
               export class D { m(x: any): void {} }\n\
               export class B<U, V> { get v(): number { return 1; } }";
    assert_eq!(single(src), ["B", "C"]);
    let none = Vec::<String>::new();
    assert_eq!(single("export class C<T> { m(x: T): void {} }"), none);
    let field = "export class C<T> {\n  v: Array<T>;\n  constructor(n: number) { this.v = []; }\n}";
    assert_eq!(single(field), none);
    assert_eq!(single("class C<T> { m(x: any): void {} }"), none);
}

#[test]
fn a_member_or_a_string_then() {
    let src = "export class C { then(f: any): void {} }";
    assert_eq!(breaches(src), one(Rule::ThenInSource, "C.then"));
    let src = "export function f(): any { return { then: 1 }; }";
    assert_eq!(breaches(src), one(Rule::ThenInSource, "then"));
    let src = "export function f(o: any): any { return o[\"then\"]; }";
    assert_eq!(breaches(src), one(Rule::ThenInSource, "then"));
    let src = "export function f(p: Promise<number>): void { p.then((x: number) => x); }";
    assert_eq!(breaches(src), Vec::new());
}

#[test]
fn the_streams_surface_exports_each_public_class_and_every_init() {
    let unit = torajs_core::ast::unit_marks::UnitSpec::named("streams", 18);
    let s = Surface::of_streams(&unit).unwrap();
    let classes: Vec<&str> = (s.exports.iter())
        .filter_map(|e| match e {
            Exported::Class(_) => Some(e.name()),
            _ => None,
        })
        .collect();
    assert_eq!(classes.len(), 13, "{classes:?}");
    assert!(classes.contains(&"__ReadableStream"));
    assert!(!classes.contains(&"__TextDecoderStream"));
    let inits = (s.names.iter())
        .filter(|(n, _)| n.contains(".init."))
        .count();
    assert!(inits > classes.len(), "{inits}");
    let init = unit.class_init_name("__ReadableStream");
    assert!(s.names.iter().any(|(n, _)| *n == init), "{init}");
}

#[test]
fn the_error_hierarchy_surface_exports_each_class_and_its_init() {
    let unit = torajs_core::ast::unit_marks::UnitSpec::named("error", 0);
    let s = Surface::of_error_hierarchy(&unit);
    let names: Vec<&str> = s.names.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names.len(), 18);
    for c in ["Error", "TypeError", "AggregateError", "SuppressedError"] {
        assert!(names.contains(&c), "{c}");
        let init = format!("__tmr.error.76d2739757769147.init.{c}");
        assert!(names.contains(&init.as_str()), "{init}");
    }
    assert_eq!(s.parent("TypeError"), Some("Error"));
    assert_eq!(source(&s), Vec::new());
}
