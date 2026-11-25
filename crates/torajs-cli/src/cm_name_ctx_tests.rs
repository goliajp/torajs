//! An arrow's parameters and return take what the call site it is
//! handed to declares, read from the member call the program wrote.
//! The class desugar rewrites `x.m(cb)` to `__cm_C__m(x, cb)` by the
//! method's name alone; that name must not type an arrow handed to a
//! builtin `then`, `map` or `forEach` on a value of another type.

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

/// The annotation of every lifted arrow's parameter named `param`.
fn param_anns(ast: &Ast, param: &str) -> Vec<Option<String>> {
    (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::FnDecl { name, params, .. } if name.starts_with("__closure_") => {
                params.iter().find(|p| p.name == param)
            }
            _ => None,
        })
        .map(|p| p.type_ann.clone())
        .collect()
}

fn seeded(src: &str, param: &str, ann: &str) {
    let ast = desugared(src);
    let anns = param_anns(&ast, param);
    assert!(!anns.is_empty(), "no arrow takes `{param}`");
    for a in anns {
        assert_eq!(a.as_deref(), Some(ann), "`{param}`\n{src}");
    }
}

const OTHER_THEN: &str = "class Other { then(cb: (v: string) => void): void { cb(\"x\"); } }\n\
     const o = new Other();\n\
     o.then((s: string) => { console.log(s); });\n";

#[test]
fn a_promise_handler_takes_no_void_slot_from_a_class_then() {
    let src = format!(
        "{OTHER_THEN}Promise.resolve(3).then((v: any) => [v, 1]).then((x: any) => {{ console.log(x); }});\n"
    );
    let ast = desugared(&src);
    assert!(
        ast.void_slot_value_fns.is_empty(),
        "{:?}",
        ast.void_slot_value_fns
    );
}

#[test]
fn a_class_receiver_keeps_the_void_slot_its_method_declares() {
    let src = "class Bag { items: number[] = [1, 2];\n\
         map(cb: (x: number) => void): void { for (const x of this.items) cb(x); } }\n\
         const b: Bag = new Bag();\n\
         b.map((x) => x * 2);\n";
    let ast = desugared(src);
    assert_eq!(
        ast.void_slot_value_fns.len(),
        1,
        "{:?}",
        ast.void_slot_value_fns
    );
}

#[test]
fn a_promise_chain_seeds_through_a_rewritten_then() {
    let src = format!(
        "{OTHER_THEN}Promise.resolve(3).then((v) => v + 1).then((w) => \"n\" + w).then((t) => {{ console.log(t); }});\n"
    );
    seeded(&src, "v", "number");
    seeded(&src, "w", "number");
    seeded(&src, "t", "string");
}

#[test]
fn an_array_chain_seeds_through_rewritten_filter_and_map() {
    let src = "class Grid { filter(f: (s: string) => boolean): Grid { return this; }\n\
         map(f: (s: string) => string): string[] { return []; } }\n\
         const xs: number[] = [1, 2, 3];\n\
         const ys = xs.filter((a) => a > 1).map((b) => b * 2);\n\
         console.log(ys.length, new Grid().map((s) => s).length);\n";
    seeded(src, "a", "number");
    seeded(src, "b", "number");
}

#[test]
fn a_local_binding_is_read_in_the_function_it_is_declared_in() {
    let src = "class X { map(f: (s: string) => string): string { return f(\"q\"); } }\n\
         const xs: X = new X();\n\
         function g(): number[] { const xs: number[] = [1, 2]; return xs.map((n) => n + 1); }\n\
         console.log(xs.map((s) => s), g());\n";
    seeded(src, "n", "number");
    seeded(src, "s", "string");
}

#[test]
fn a_generic_class_reads_the_method_through_its_type_arguments() {
    let src = "class Box<T> { items: T[]; constructor(items: T[]) { this.items = items; }\n\
         fold<R>(cb: (acc: R, x: T) => R, init: R): R {\n\
         let acc = init; for (const x of this.items) acc = cb(acc, x); return acc; } }\n\
         const b: Box<number> = new Box<number>([1, 2, 3]);\n\
         console.log(b.fold((acc, el) => acc + el, 10));\n";
    seeded(src, "el", "number");
}

#[test]
fn an_asserted_method_read_is_typed_by_the_assertion() {
    let src = "type F = (cb: (x: number) => void) => void;\n\
         class Bag { each(cb: (x: number) => void): void { cb(1); } }\n\
         const b = new Bag();\n\
         (b.each as F)((k) => { console.log(k + 1); });\n";
    seeded(src, "k", "number");
}

#[test]
fn an_override_written_the_same_way_still_seeds() {
    let src = "class A { each(cb: (x: number) => void): void { cb(1); } }\n\
         class B extends A { each(cb: (x: number) => void): void { cb(2); } }\n\
         const a: A = new B();\n\
         a.each((q) => { console.log(q + 1); });\n";
    seeded(src, "q", "number");
}

#[test]
fn an_override_written_another_way_does_not_seed() {
    let src = "class A { each(cb: (x: number) => void): void { cb(1); } }\n\
         class B extends A { each(cb: (x: any) => void): void { cb(\"two\"); } }\n\
         const a: A = new B();\n\
         a.each((q) => { console.log(q); });\n";
    let ast = desugared(src);
    assert_ne!(param_anns(&ast, "q"), vec![Some("number".to_string())]);
}

#[test]
fn a_write_on_an_object_of_another_type_leaves_the_class_seed() {
    let src = "class Bag { each(cb: (x: number) => void): void { cb(1); } }\n\
         const other: { each: (s: string) => string } = { each: (s: string) => s };\n\
         other.each = (s: string) => s + \"!\";\n\
         const b = new Bag();\n\
         b.each((z) => { console.log(z + 1); });\n";
    seeded(src, "z", "number");
}

#[test]
fn a_let_initialized_by_a_builtin_call_takes_no_class_return() {
    let src = "class Grid { map(f: (x: number) => number): number[] { return [f(1)]; } }\n\
         const g = new Grid();\n\
         const strs: string[] = [\"a\"];\n\
         const ys = strs.map((s) => s + \"!\");\n\
         ys.forEach((y) => { console.log(y); });\n\
         const r = g.map((x) => x * 2);\n\
         r.forEach((v) => { console.log(v); });\n";
    let ast = desugared(src);
    assert_ne!(param_anns(&ast, "y"), vec![Some("number".to_string())]);
    seeded(src, "v", "number");
}

/// Two generators keep same-named locals on their own frames.
#[test]
fn a_generator_local_reads_its_own_frame() {
    let src = "class Bag { forEach(cb: (n: number, tag: string) => void): void { cb(1, \"one\"); } }\n\
         function* g1(): Generator<string> { const fs = new Bag(); const out: string[] = [];\n\
         yield \"s\"; fs.forEach((n, tag) => { out.push(tag + (n + 1)); }); yield out.join(\",\"); }\n\
         function* g2(): Generator<string> { const fs: string[] = [\"a\"]; const out: string[] = [];\n\
         yield \"t\"; fs.forEach((s) => { out.push(s.toUpperCase()); }); yield out.join(\",\"); }\n\
         console.log([...g1()].join(\"|\"), [...g2()].join(\"|\"));\n";
    // each body also has an any-receiver twin, whose frame reads as any
    let ast = desugared(src);
    let (tag, s) = (param_anns(&ast, "tag"), param_anns(&ast, "s"));
    assert!(tag.contains(&Some("string".to_string())), "{tag:?}");
    assert!(s.contains(&Some("string".to_string())), "{s:?}");
    assert!(!s.contains(&Some("number".to_string())), "{s:?}");
}

#[test]
fn an_inherited_method_seeds_from_the_ancestor_that_declares_it() {
    let src = "class Bag { visit(fn: (x: number) => void): void { fn(1.5); } }\n\
         class Sub extends Bag {}\n\
         const sub = new Sub();\n\
         sub.visit((w) => { console.log(w * 2); });\n";
    seeded(src, "w", "number");
}
