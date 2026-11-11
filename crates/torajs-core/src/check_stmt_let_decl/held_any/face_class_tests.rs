//! A binding declared with a class or a function type that holds an
//! `any` value keeps its declared type for the TypeScript rules: what
//! tsc refuses through the declared type is refused, as through a
//! binding that holds an instance, and what it accepts still compiles.

fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check(&ast).map(|_| ())
}

const CLASS: &str = "class C { n: number = 1; m(s: number): number { return s + this.n } \
     set s(v: number) { this.n = v } get g(): number { return this.n } }\n";

fn held_class(body: &str) -> String {
    format!("{CLASS}function f(v: any) {{ const q: C = v; {body} }}\nf(new C());\n")
}

fn held_fn(body: &str) -> String {
    format!(
        "function id(x: number): number {{ return x }}\n\
         function f(v: any) {{ const g: (x: number) => number = v; {body} }}\nf(id);\n"
    )
}

fn refused(src: &str, needle: &str) {
    let err = check_src(src).expect_err("program must be refused");
    assert!(err.contains(needle), "{err}");
}

fn accepted(src: &str) {
    assert!(check_src(src).is_ok(), "{:?}", check_src(src));
}

#[test]
fn a_held_class_binding_reads_its_declared_members() {
    refused(
        &held_class("const s: string = q.n"),
        "declared String, init has Number",
    );
    refused(
        &held_class("const s: string = q.g"),
        "declared String, init has Number",
    );
    refused(
        &held_class("const s: string = q.m(1)"),
        "declared String, init has Number",
    );
    refused(
        &held_class("const z = q.m(1); const s: string = z"),
        "init has Number",
    );
}

#[test]
fn a_held_class_binding_calls_its_declared_methods() {
    refused(
        &held_class("q.m(\"x\")"),
        "argument 0: expected Number, got String",
    );
    refused(&held_class("q.m()"), "expected 1 argument(s), got 0");
}

#[test]
fn a_held_class_binding_stores_at_its_declared_types() {
    refused(
        &held_class("q.n = \"s\""),
        "field is Number, value is String",
    );
    refused(
        &held_class("q.s = \"x\""),
        "setter expects Number, value is String",
    );
}

#[test]
fn a_held_function_binding_takes_its_declared_arguments() {
    refused(
        &held_fn("g(\"x\")"),
        "argument 0: expected Number, got String",
    );
    refused(&held_fn("g()"), "expected 1 argument(s), got 0");
    refused(&held_fn("const s: string = g(1)"), "init has Number");
}

#[test]
fn what_the_declared_type_admits_still_compiles() {
    // without the setter: this harness runs no pass that gives a
    // setter's body its `void` return
    let plain = |body: &str| held_class(body).replace(" set s(v: number) { this.n = v }", "");
    accepted(&plain("console.log(q.n + q.m(2) + q.g, typeof q.m)"));
    accepted(&plain("q.n = 3"));
    accepted(&held_fn("console.log(g(2), g.length)"));
}

#[test]
fn a_generic_signature_holds_no_argument_to_one_type() {
    accepted(
        "class G { id<T>(x: T): T { return x } \
         size<T>(xs: T[] | undefined): number { return xs ? xs.length : 0 } }\n\
         function f(v: any) { const q: G = v; console.log(q.id(\"x\"), q.id(1), q.size([1])) }\n\
         f(new G());\n",
    );
}

// no single argument meets each parameter past a spread: the second
// parameter here is met by the tuple's second element, as tsc reads it
#[test]
fn a_spread_argument_ends_a_held_call_check() {
    accepted(
        "function add(a: number, b: number): number { return a + b }\n\
         function f(v: any) { const g: (a: number, b: number) => number = v; \
         const t: [number, number] = [1, 2]; console.log(g(...t)) }\nf(add);\n",
    );
}

fn held_arr(body: &str) -> String {
    format!("function f(v: any) {{ const s: number[] = v; {body} }}\nf([1]);\n")
}

#[test]
fn a_held_array_binding_reads_its_declared_members() {
    refused(
        &held_arr("const n: string = s.length"),
        "declared String, init has Number",
    );
    refused(
        &held_arr("const n: string = s[0]"),
        "declared String, init has Number",
    );
    accepted(&held_arr(
        "const n: number = s.length + s[0]; console.log(n)",
    ));
}

// a callback taking fewer parameters than the method hands it is one the
// typed array call admits, and so does a held one
#[test]
fn a_held_array_binding_calls_its_methods_as_a_typed_one() {
    accepted(
        "function show(v: any): string { return typeof v }\n\
         function f(v: any) { const a: any[] = v; a.forEach(show); \
         console.log(a.map(show).join(\",\")) }\nf([1]);\n",
    );
}

fn held_arr_of_str(body: &str) -> String {
    format!("function f(v: any) {{ const s: string[] = v; {body} }}\nf([\"abc\"]);\n")
}

// a builtin method read off a held string may leave its optional
// parameters out, as on a typed string; the arguments given still meet
// theirs
#[test]
fn a_builtin_method_off_a_held_read_leaves_optional_arguments_out() {
    accepted(&held_arr_of_str(
        "const t: string = s[0].slice(1) + s[0].indexOf(\"b\"); console.log(t)",
    ));
    accepted(
        "class N { s: string = \"\" }\n\
         function f(v: any) { const q: N = v; console.log(q.s.slice(1), q.s.split(\"b\")) }\n\
         f(new N());\n",
    );
    refused(
        &held_arr_of_str("console.log(s[0].slice(\"x\"))"),
        "argument 0: expected Number, got String",
    );
}
