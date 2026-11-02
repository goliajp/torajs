//! Which refused stores widen an array binding and which stay refused.

fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check_with_arity(&ast).map(|_| ())
}

fn refused(src: &str) -> String {
    check_src(src).expect_err(src)
}

fn accepted(src: &str) {
    let r = check_src(src);
    assert!(r.is_ok(), "{r:?}\n{src}");
}

#[test]
fn a_nullish_push_into_an_annotated_array_is_refused() {
    refused("const b: number[] = [];\nb.push(undefined);\nconsole.log(b.length);\n");
    refused("const b: string[] = [\"a\"];\nb.unshift(null);\nconsole.log(b.length);\n");
}

#[test]
fn a_nullish_push_into_an_alias_of_an_annotated_array_is_refused() {
    refused(
        "function f() {\n  const b: number[] = [];\n  const c = b;\n  c.unshift(null);\n  \
         return b.length;\n}\nconsole.log(f());\n",
    );
    refused(
        "const b: number[] = [1];\nlet c = [2];\nc = b;\nc.push(null);\nconsole.log(c.length);\n",
    );
}

#[test]
fn a_nullish_push_into_an_unannotated_array_widens_every_holder() {
    accepted("const a = [1, 2];\na.push(null);\nconsole.log(a.length);\n");
    accepted("const a = [1];\nconst c = a;\nc.push(null);\nconsole.log(a.length, String(a[1]));\n");
}

#[test]
fn an_annotated_array_still_widens_for_a_nullable_element_parameter() {
    accepted(
        "function sum(p: (number | null)[]): number { return p.length; }\n\
         const nums: number[] = [1, 2];\nconsole.log(sum(nums));\n",
    );
}

#[test]
fn a_program_still_refused_after_widening_reports_the_first_check() {
    let err = refused("const a = [1];\na.push(null);\nconst s: string = 5;\nconsole.log(a, s);\n");
    assert!(err.contains("got Null"), "{err}");
    assert!(err.contains("type mismatch on `s`"), "{err}");
}
