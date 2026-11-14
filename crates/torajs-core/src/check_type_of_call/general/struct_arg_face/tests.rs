//! A struct argument hiding `any` under a typed field of the parameter:
//! taken by a reading declared callee's clone, refused everywhere else
//! while the `any` is written in the calling body.

fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check(&ast).map(|_| ())
}

const H: &str = "type P = { b: { k: number } };\n\
                 const h: { b: any } = { b: { k: 7 } };\n";

fn admitted(body: &str) {
    let src = format!("{H}{body}");
    if let Err(e) = check_src(&src) {
        panic!("{src}\nmust be admitted, got: {e}");
    }
}

fn refused(body: &str) {
    let src = format!("{H}{body}");
    let err = check_src(&src).expect_err(&src);
    assert!(
        err.contains("holds an `any` value"),
        "{src}\nwrong refusal: {err}"
    );
}

#[test]
fn reading_declared_callee_takes_a_clone() {
    admitted("function f(o: P): number { return o.b.k; }\nf(h);\n");
}

#[test]
fn optional_parameter_of_a_reading_callee_takes_a_clone() {
    admitted("function f(o?: P): number { return o === undefined ? 0 : o.b.k; }\nf(h);\n");
}

#[test]
fn callee_handing_the_parameter_on_refuses() {
    refused("const kept: P[] = [];\nfunction f(o: P): void { kept.push(o); }\nf(h);\n");
    refused("const d: P = { b: { k: 0 } };\nfunction f(o: P): P { return o || d; }\nf(h);\n");
}

#[test]
fn method_parameter_refuses() {
    refused("class C { m(o: P): number { return o.b.k; } }\nnew C().m(h);\n");
}

#[test]
fn constructor_parameter_refuses() {
    refused("class C { k: number; constructor(o: P) { this.k = o.b.k; } }\nnew C(h);\n");
}

#[test]
fn function_value_parameter_refuses() {
    refused("const g = (o: P): number => o.b.k;\nconst g2 = g;\ng2(h);\n");
}

/// The generic call lane refuses it on its own terms, before this one.
#[test]
fn generic_callee_refuses() {
    let src = format!("{H}function f<T>(o: P, t: T): number {{ return o.b.k; }}\nf(h, 1);\n");
    assert!(check_src(&src).is_err(), "{src}");
}
