fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check(&ast).map(|_| ())
}

const H: &str = "type P = { b: { k: number } };\n\
                 const h: { b: any } = { b: { k: 7 } };\n";

/// The binding holds `h` as a box and reads its members by name
/// (`let_widen`'s `held_struct`).
#[test]
fn annotated_binding_of_another_object_is_admitted() {
    let src = format!("{H}const q: P = h;\nconsole.log(q.b.k);\n");
    if let Err(e) = check_src(&src) {
        panic!("{src}\nmust be admitted, got: {e}");
    }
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

const X: &str = "type P = { b: { k: number } };\n";

/// `e` is a literal given an expando property, written in the same
/// body as `h`, which holds it under `b`; the slot types `b`
/// `{ k: number }`.
const E: &str = "const e = { k: 7 };\n\
                 (e as any).tag = \"t\";\n\
                 const h = { b: e };\n";

fn refused_at(body: &str, at: &str) {
    let src = format!("{X}{body}");
    let err = check_src(&src).expect_err(&src);
    assert!(
        err.contains(&super::refusal(at)),
        "{src}\nwrong refusal: {err}"
    );
}

fn admitted(body: &str) {
    let src = format!("{X}{body}");
    if let Err(e) = check_src(&src) {
        panic!("{src}\nmust be admitted, got: {e}");
    }
}

#[test]
fn a_declared_return_refuses() {
    refused_at(
        &format!("function f(): P {{ {E}return h; }}\nconsole.log(f().b.k);\n"),
        "return",
    );
}

#[test]
fn an_array_element_refuses() {
    let at = "array element";
    refused_at(&format!("{E}const xs: P[] = [h];\n"), at);
    refused_at(&format!("{E}const xs: P[] = [];\nxs.push(h);\n"), at);
    refused_at(&format!("{E}const xs: P[] = [];\nxs.unshift(h, h);\n"), at);
    refused_at(
        &format!("{E}const xs: P[] = [{{ b: {{ k: 1 }} }}];\nxs[0] = h;\n"),
        at,
    );
}

#[test]
fn an_object_literal_field_refuses() {
    refused_at(
        &format!("{E}const w: {{ p: P }} = {{ p: h }};\n"),
        "object literal field",
    );
}

#[test]
fn a_field_write_refuses() {
    refused_at(
        &format!("{E}const w: {{ p: P }} = {{ p: {{ b: {{ k: 1 }} }} }};\nw.p = h;\n"),
        "field write",
    );
    refused_at(
        &format!("class C {{ p: P; constructor() {{ {E}this.p = h; }} }}\n"),
        "field write",
    );
}

#[test]
fn an_annotated_binding_of_each_written_source_is_admitted() {
    admitted("const m: any = { k: 9 };\nconst h = { b: m };\nconst q: P = h;\n");
    admitted("const h = { b: { k: 1 } as any };\nconst q: P = h;\n");
    admitted("const m = { k: 1 } as any;\nlet h = { b: m };\nlet q: P = h;\n");
    admitted(&format!(
        "{E}const q: P = h;\nconsole.log(q.b.k, q === h);\n"
    ));
}

#[test]
fn an_annotated_binding_hiding_any_holds_the_box() {
    for body in [
        format!("{E}const q: P = h;\n"),
        format!("{MKH}const s = mkh();\nconst q: P = s;\n"),
    ] {
        let src = format!("{X}{body}console.log(q.b.k);\n");
        let tokens = crate::lexer::tokenize(&src).expect("lex");
        let mut ast = crate::parser::parse(&src, &tokens).expect("parse");
        crate::ast::desugar_classes(&mut ast);
        crate::ast::lift_arrow_fns(&mut ast);
        let (_, types) = crate::check::check_with_types(&ast).expect("admitted");
        let widened = crate::let_widen::collect_cross_type_widen_inits(&ast, Some(&types));
        let held = (ast.stmts.iter()).any(|s| {
            matches!(s, crate::ast::Stmt::LetDecl { name, init, .. }
                if name == "q" && widened.contains(init))
        });
        assert!(held, "{src}\n`q` must hold the box");
    }
}

#[test]
fn a_literal_initializer_is_not_held() {
    let src = format!("{X}const m: any = {{ k: 9 }};\nconst q: P = {{ b: m }};\n");
    let tokens = crate::lexer::tokenize(&src).expect("lex");
    let mut ast = crate::parser::parse(&src, &tokens).expect("parse");
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    let (_, types) = crate::check::check_with_types(&ast).expect("admitted");
    let widened = crate::let_widen::collect_cross_type_widen_inits(&ast, Some(&types));
    assert!(widened.is_empty(), "{src}\nwidened {widened:?}");
}

#[test]
fn the_same_positions_take_a_value_without_any() {
    let fit = "const g = { b: { k: 7 } };\n";
    admitted(&format!(
        "{fit}function f(): P {{ return g; }}\n\
         const xs: P[] = [g];\nxs.push(g);\nxs[0] = g;\n\
         const w: {{ p: P }} = {{ p: g }};\nw.p = g;\n\
         class C {{ p: P = g; }}\nconsole.log(f().b.k, new C().p.b.k);\n"
    ));
}

#[test]
fn a_literal_member_that_is_any_itself_is_stored() {
    admitted(
        "const m: any = { k: 9 };\nconst xs: P[] = [{ b: m }];\n\
         const w: { p: P } = { p: { b: m } };\n",
    );
}

/// `mkh` returns an object whose `b` is `any`: the `any` is known from
/// its return type only.
const MKH: &str = "function mkh(): { b: any } { return { b: { k: 7 } }; }\n";

#[test]
fn an_any_known_from_types_alone_is_admitted() {
    for body in [
        "const q: P = mkh();\n",
        "const s = mkh();\nconst q: P = s;\n",
        "const xs: P[] = [mkh()];\nxs.push(mkh());\n",
        "function f(): P { return mkh(); }\n",
        "function f(o: { b: any }): P { const q: P = o; return o; }\n",
        "class C { m(o: P): number { return o.b.k; } }\nconst s = mkh();\nnew C().m(s);\n",
        "let t = { b: { k: 1 } as any };\nt = mkh();\nconst q: P = t;\n",
    ] {
        admitted(&format!("{MKH}{body}"));
    }
}

#[test]
fn a_source_in_another_body_is_admitted() {
    admitted(&format!("{E}function f(): P {{ return h; }}\n"));
    admitted(&format!(
        "{E}class C {{ p: P = h; }}\nconsole.log(new C().p.b.k);\n"
    ));
    admitted(&format!(
        "{E}class C {{ p: P; constructor() {{ this.p = h; }} }}\n"
    ));
}
