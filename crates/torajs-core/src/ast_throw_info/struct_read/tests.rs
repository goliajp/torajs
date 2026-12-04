use std::collections::HashSet;

/// The program's may-throw set, as pass 0.5 settles it.
fn may_throw(src: &str) -> crate::ssa_lower::throw_calls::Predicted {
    let tokens = crate::lexer::tokenize(src).expect("lexes");
    let mut ast = crate::parser::parse(src, &tokens).expect("parses");
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    let a = crate::check::check_with_arity(&ast).expect("checks");
    let held = HashSet::new();
    let scans = crate::ssa_lower_ctx_state::ModuleScans::of(&a.5.mono_ast, &a.1);
    let mut module = crate::ssa::Module::default();
    crate::ssa_lower_pass_0_5::run(&a.1, &mut module, &a.5, (&held, &scans)).may_throw
}

/// `q` holds an object whose field `key` is a number, cast to the
/// object type `ty` whose `key` is an object: its reads go by name.
fn noted(ty: &str, key: &str) -> String {
    format!(
        "type P = {ty};\nfunction mkh(): {{ {key}: any }} {{ return {{ {key}: 5 }}; }}\n\
         const q = mkh() as P;\n"
    )
}

/// The same program whose `q` is a literal of the type, so nothing is
/// noted.
fn plain(ty: &str, key: &str) -> String {
    format!("type P = {ty};\nconst q: P = {{ {key}: {{ k: 1 }} }};\n")
}

fn raises(prelude: &str, body: &str, f: &str) -> bool {
    may_throw(&format!("{prelude}{body}")).holds(f)
}

#[test]
fn a_member_read_through_a_noted_type_raises() {
    let body = "function show(r: P): string { return typeof r.b; }\nshow(q);\n";
    let ty = "{ b: { k: number } }";
    assert!(raises(&noted(ty, "b"), body, "show"));
    assert!(!raises(&plain(ty, "b"), body, "show"));
}

#[test]
fn a_spread_literal_of_a_noted_source_reads_its_receivers_by_name() {
    let body = "function g(r: { b: { k: number }, w: number }): string { return typeof r.b; }\n\
                console.log(g({ ...q, w: 1 }));\n";
    let ty = "{ b: { k: number } }";
    assert!(raises(&noted(ty, "b"), body, "g"));
    assert!(!raises(&plain(ty, "b"), body, "g"));
}

#[test]
fn a_spread_of_a_noted_receiver_copies_by_name() {
    let body = "function cp(r: P): number { const c = { ...r }; return 1; }\ncp(q);\n";
    let ty = "{ b: { k: number } }";
    assert!(raises(&noted(ty, "b"), body, "cp"));
    assert!(!raises(&plain(ty, "b"), body, "cp"));
}

#[test]
fn a_literal_string_key_reads_the_member_it_names() {
    let ty = "{ \"a-b\": { k: number } }";
    let body = "function f(r: P): string { return typeof r[\"a-b\"]; }\nf(q);\n";
    assert!(raises(&noted(ty, "\"a-b\""), body, "f"));
    assert!(!raises(&plain(ty, "\"a-b\""), body, "f"));
}

#[test]
fn a_literal_number_key_reads_the_member_it_names() {
    let ty = "{ 0: { k: number } }";
    let body = "function f(r: P): string { return typeof r[0]; }\nf(q);\n";
    assert!(raises(&noted(ty, "0"), body, "f"));
    assert!(!raises(&plain(ty, "0"), body, "f"));
}

#[test]
fn an_optional_literal_key_read_raises_as_the_plain_one() {
    let ty = "{ \"a-b\": { k: number } }";
    let body = "function f(r: P | null): string { return typeof r?.[\"a-b\"]; }\nf(q);\n";
    assert!(raises(&noted(ty, "\"a-b\""), body, "f"));
    assert!(!raises(&plain(ty, "\"a-b\""), body, "f"));
}

#[test]
fn a_destructured_literal_key_reads_the_member_it_names() {
    // the pattern's nullish check names the class the prelude declares,
    // and its `throw` marks the fn whatever the read does: only the
    // noted program is asked
    let te = "class TypeError { message: string; constructor(m: string) { this.message = m; } }\n";
    let ty = "{ \"a-b\": { k: number } }";
    let body = format!(
        "{te}function f(r: P): string {{ const {{ \"a-b\": x }} = r; return typeof x; }}\nf(q);\n"
    );
    let body = body.as_str();
    assert!(raises(&noted(ty, "\"a-b\""), body, "f"));
    let num = "{ 0: { k: number } }";
    let body = format!(
        "{te}function f(r: P): string {{ const {{ 0: x }} = r; return typeof x; }}\nf(q);\n"
    );
    assert!(raises(&noted(num, "0"), &body, "f"));
}
