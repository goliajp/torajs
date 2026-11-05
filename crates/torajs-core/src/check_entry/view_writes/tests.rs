//! A write through an assertion is checked against the asserted type.

fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check_with_arity(&ast).map(|_| ())
}

fn refused(src: &str) {
    let e = check_src(src).expect_err(src);
    assert!(e.contains("writing through `as "), "{e}\n{src}");
}

fn accepted(src: &str) {
    let r = check_src(src);
    assert!(r.is_ok(), "{r:?}\n{src}");
}

#[test]
fn a_value_that_does_not_fit_the_asserted_type_is_refused() {
    refused("let k: any = 1;\n(k as number) = \"s\";\nconsole.log(k);\n");
    refused("let k = 1;\n(k as any as number) = \"s\";\nconsole.log(k);\n");
    refused("let k: string = \"\";\n(k as unknown as number) = \"s\";\nconsole.log(k);\n");
    refused("const o: { v: any } = { v: 1 };\n(o.v as number) = \"s\";\nconsole.log(o.v);\n");
    refused("const a: any[] = [1];\n(a[0] as number) = \"s\";\nconsole.log(a[0]);\n");
}

#[test]
fn a_value_that_fits_the_asserted_type_is_written() {
    accepted("let k: any = 1;\n(k as number) = 2;\nconsole.log(k);\n");
    accepted("let k: string = \"\";\n(k as unknown as number) = 5;\nconsole.log(k);\n");
    accepted("let k = \"a\";\n(k as unknown as number) = 5;\nconsole.log(k);\n");
    accepted("const o: { v: any } = { v: 1 };\n(o.v as number) = 3;\nconsole.log(o.v);\n");
    accepted("let k = 1;\n(k as any) = \"s\";\nconsole.log(k);\n");
}
