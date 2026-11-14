fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check(&ast).map(|_| ())
}

const H: &str = "type P = { b: { k: number } };\n\
                 const h: { b: any } = { b: { k: 7 } };\n";

#[test]
fn annotated_binding_of_another_object_refuses() {
    let src = format!("{H}const q: P = h;\nconsole.log(q.b.k);\n");
    let err = check_src(&src).expect_err(&src);
    assert!(err.contains(super::WHY), "{src}\nwrong refusal: {err}");
}

#[test]
fn annotated_binding_of_a_fresh_literal_stores_its_fields() {
    let src = format!("{H}const e: any = {{ k: 7 }};\nconst q: P = {{ b: e }};\n");
    if let Err(e) = check_src(&src) {
        panic!("{src}\nmust be admitted, got: {e}");
    }
}

#[test]
fn any_typed_field_of_the_slot_takes_any() {
    let src = format!("{H}const q: {{ b: any }} = h;\n");
    if let Err(e) = check_src(&src) {
        panic!("{src}\nmust be admitted, got: {e}");
    }
}

#[test]
fn a_class_typed_field_takes_any() {
    let src = "class H { n: number; constructor(n: number) { this.n = n; } }\n\
               const a: any = new H(1);\n\
               const pack = { h: a };\n\
               const b: { h: H } = pack;\n\
               console.log(b.h.n);\n";
    if let Err(e) = check_src(src) {
        panic!("{src}\nmust be admitted, got: {e}");
    }
}
