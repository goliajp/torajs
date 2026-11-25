//! The parameter type an arrow handed to a method of an awaited,
//! unannotated binding gets, read through the whole front end (async
//! bodies, classes and arrows are desugared before the table is built).
//! Each arrow names its parameter uniquely so the lifted function is
//! found by that name.

use torajs_core::ast::{Ast, Stmt};
use torajs_core::{lexer, parser};

fn desugared(src: &str) -> Ast {
    let tokens = lexer::tokenize(src).expect("fixture lexes");
    let mut ast = parser::parse(src, &tokens).expect("fixture parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    torajs_unit_build::run_ast_prelude(&mut ast).expect("prelude");
    torajs_unit_build::run_ast_desugar_pipeline(&mut ast).expect("desugar");
    ast
}

/// The annotation of the lifted arrow's parameter `param`.
fn param_ann(src: &str, param: &str) -> Option<String> {
    let ast = desugared(src);
    let mut found = (ast.stmts.iter()).filter_map(|s| match s {
        Stmt::FnDecl { name, params, .. } if name.starts_with("__closure_") => {
            params.iter().find(|p| p.name == param)
        }
        _ => None,
    });
    let p = found.next().expect("one arrow with that parameter");
    assert!(found.next().is_none(), "two arrows name `{param}`");
    p.type_ann.clone()
}

fn typed(src: &str, param: &str, ann: &str) {
    assert_eq!(param_ann(src, param).as_deref(), Some(ann), "{src}");
}

fn untyped(src: &str, param: &str) {
    let got = param_ann(src, param);
    assert!(
        got.is_none() || got.as_deref() == Some("any"),
        "{got:?}\n{src}"
    );
}

const AB: &str = "class A { run(cb: (n: number) => string): string { return cb(1); } }\n\
     class B { run(cb: (s: string) => string): string { return cb(\"b\"); } }\n";

const MK: &str = "function mk(): Promise<A> { return Promise.resolve(new A()); }\n";

#[test]
fn an_awaited_call_proved_to_settle_a_class_types_the_arrow() {
    let src = format!(
        "{AB}{MK}async function main(): Promise<void> {{ const x = await mk(); console.log(x.run((a) => typeof a)); }}\n\
         main();\n"
    );
    typed(&src, "a", "number");
}

#[test]
fn an_async_callee_returning_an_object_stays_untyped() {
    // the sniff proves only primitive returns: an object may carry a
    // `then` the promise adopts
    let src = format!(
        "{AB}async function mk(): Promise<A> {{ return new A(); }}\n\
         async function main(): Promise<void> {{ const x = await mk(); console.log(x.run((a) => typeof a)); }}\n\
         main();\n"
    );
    untyped(&src, "a");
}

#[test]
fn an_awaited_binding_reads_the_one_awaited_before_it() {
    let src = "class Leaf { sum(cb: (n: number) => number): number { return cb(1); } }\n\
         class Tree { leaf(): Promise<Leaf> { return Promise.resolve(new Leaf()); } }\n\
         function open(): Promise<Tree> { return Promise.resolve(new Tree()); }\n\
         async function main(): Promise<void> { const t = await open(); const l = await t.leaf(); console.log(l.sum((a) => a + 0.5)); }\n\
         main();\n";
    typed(src, "a", "number");
}

#[test]
fn a_let_assigned_anywhere_stays_untyped() {
    let src = format!(
        "{AB}{MK}async function main(): Promise<void> {{ const o: any = new B(); let x = await mk(); console.log(x.run((a) => typeof a)); x = o; }}\n\
         main();\n"
    );
    untyped(&src, "a");
}

#[test]
fn a_let_a_generator_writes_stays_untyped() {
    let src = format!(
        "{AB}{MK}async function main(): Promise<void> {{ let x = await mk();\n\
         function* g() {{ x = new A(); yield 0; }}\n\
         console.log([...g()].length, x.run((a) => typeof a)); }}\n\
         main();\n"
    );
    untyped(&src, "a");
}

#[test]
fn a_let_never_assigned_is_typed() {
    let src = format!(
        "{AB}{MK}async function main(): Promise<void> {{ let x = await mk(); console.log(x.run((a) => typeof a)); }}\n\
         main();\n"
    );
    typed(&src, "a", "number");
}

#[test]
fn a_promise_resolving_a_value_of_any_kind_stays_untyped() {
    let src = format!(
        "{AB}function g(): any {{ return new B(); }}\n\
         function mk(): Promise<A> {{ return Promise.resolve(g()); }}\n\
         async function main(): Promise<void> {{ const x = await mk(); console.log(x.run((a) => typeof a)); }}\n\
         main();\n"
    );
    untyped(&src, "a");
}

#[test]
fn a_class_with_a_then_stays_untyped() {
    let src = "class T { then(ok: (v: number) => void): void { ok(1); } run(cb: (n: number) => string): string { return cb(1); } }\n\
         class U extends T {}\n\
         function mk(): Promise<U> { return Promise.resolve(new U()); }\n\
         async function main(): Promise<void> { const x = await mk(); console.log(x.run((a) => typeof a)); }\n\
         main();\n";
    untyped(src, "a");
}

#[test]
fn an_awaited_number_array_types_the_element() {
    let src = "function load(): Promise<number[]> { return Promise.resolve(0).then((): number[] => [1, 2]); }\n\
         async function main(): Promise<void> { const xs = await load(); console.log(xs.map((a) => a * 2).join(\",\")); }\n\
         main();\n";
    typed(src, "a", "number");
}

#[test]
fn an_awaited_array_of_objects_stays_untyped() {
    let src = "type P = { right: number };\n\
         function load(): Promise<P[]> { return Promise.resolve(0).then((): P[] => [{ right: 0.25 }]); }\n\
         async function main(): Promise<void> { const xs = await load(); console.log(xs.map((a) => a.right).join(\",\")); }\n\
         main();\n";
    untyped(src, "a");
}

#[test]
fn a_var_declared_twice_stays_untyped() {
    let src = format!(
        "{AB}{MK}async function mkB(): Promise<any> {{ return new B(); }}\n\
         async function main(): Promise<void> {{ var x = await mk(); console.log(x.run((a) => typeof a)); var x = await mkB(); }}\n\
         main();\n"
    );
    untyped(&src, "a");
}

#[test]
fn another_function_does_not_read_a_same_named_awaited_binding() {
    let src = format!(
        "{AB}{MK}function pick(): any {{ return new B(); }}\n\
         async function f(): Promise<void> {{ const x = await mk(); console.log(x.run((a) => typeof a)); }}\n\
         function g(): void {{ const x = pick(); console.log(x.run((b) => typeof b)); }}\n\
         f(); g();\n"
    );
    typed(&src, "a", "number");
    untyped(&src, "b");
}

#[test]
fn an_await_is_not_a_read_of_a_field_named_value() {
    let src = "class Inner { each(cb: (s: string) => string): string { return cb(\"in\"); } }\n\
         class Box { value: Inner = new Inner(); each(cb: (n: number) => string): string { return cb(5); } }\n\
         async function main(): Promise<void> { const b: Box = new Box(); console.log((await b).each((a) => typeof a)); }\n\
         main();\n";
    untyped(src, "a");
}

#[test]
fn a_promise_binding_proves_nothing() {
    // the checker gives `p` the face `Promise<any>` once its
    // initializer resolves a value of any kind
    let src = format!(
        "{AB}function g(): any {{ return new B(); }}\n\
         function mk(): Promise<A> {{ const p: Promise<A> = Promise.resolve(g()); return p; }}\n\
         async function main(): Promise<void> {{ const x = await mk(); console.log(x.run((a) => typeof a)); }}\n\
         main();\n"
    );
    untyped(&src, "a");
}

#[test]
fn a_then_whose_handler_declares_no_return_proves_nothing() {
    let src = format!(
        "{AB}function g(): any {{ return new B(); }}\n\
         function mk0(): Promise<A> {{ return Promise.resolve(g()); }}\n\
         function mk(): Promise<A> {{ return mk0().then((v) => v); }}\n\
         async function main(): Promise<void> {{ const x = await mk(); console.log(x.run((a) => typeof a)); }}\n\
         main();\n"
    );
    untyped(&src, "a");
}

#[test]
fn a_then_whose_handler_declares_its_return_proves_it() {
    let src = format!(
        "{AB}function mk(): Promise<A> {{ return Promise.resolve(1).then((n): A => new A()); }}\n\
         async function main(): Promise<void> {{ const x = await mk(); console.log(x.run((a) => typeof a)); }}\n\
         main();\n"
    );
    typed(&src, "a", "number");
}

#[test]
fn resolving_a_declared_return_proves_nothing() {
    // `h` may be retyped to return any, as it returns `g()`
    let src = format!(
        "{AB}function g(): any {{ return new B(); }}\n\
         function h(): A {{ return g(); }}\n\
         function mk(): Promise<A> {{ return Promise.resolve(h()); }}\n\
         async function main(): Promise<void> {{ const x = await mk(); console.log(x.run((a) => typeof a)); }}\n\
         main();\n"
    );
    untyped(&src, "a");
}

#[test]
fn resolving_an_awaited_binding_proves_its_type() {
    let src = format!(
        "{AB}{MK}async function main(): Promise<void> {{ const y = await mk(); const x = await Promise.resolve(y); console.log(x.run((a) => typeof a)); }}\n\
         main();\n"
    );
    typed(&src, "a", "number");
}
