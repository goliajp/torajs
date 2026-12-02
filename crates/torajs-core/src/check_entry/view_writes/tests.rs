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

#[test]
fn an_update_through_an_assertion_steps_a_mutable_binding() {
    accepted("let k: string = \"5\";\n(k as any)++;\nconsole.log(k);\n");
    accepted("let k = \"5\";\n--(k as any);\nconsole.log(k);\n");
    accepted("let k: string = \"5\";\n(k as unknown as number)++;\nconsole.log(k);\n");
    accepted("let o = { a: 1 };\n(o as any)++;\nconsole.log(o);\n");
    accepted("let g: string = \"5\";\nfunction f(): void { (g as any)++; }\nf();\n");
    accepted("let b: bigint = 1n;\n(b as any)++;\nconsole.log(b);\n");
    // a heap-typed binding holds the stepped number as it is
    accepted("let m: Map<string, number> = new Map();\n(m as any)++;\nconsole.log(m);\n");
    // an array binding an `any` value reaches holds that value, so its
    // slot takes the stepped number
    accepted("let xs: number[] = [1];\n(xs as any)++;\nconsole.log(xs);\n");
}

#[test]
fn an_update_without_a_lane_stays_refused() {
    let refused = |src: &str| {
        let e = check_src(src).expect_err(src);
        assert!(
            e.contains("post-increment requires a number target"),
            "{e}\n{src}"
        );
    };
    refused("let k: string = \"5\";\n(k as unknown)++;\nconsole.log(k);\n");
    refused("let k: string = \"5\";\n(k as string)++;\nconsole.log(k);\n");
    // a parameter of an object type, and one a closure steps
    refused("function f(k: { a: number }): void { (k as any)++; }\nf({ a: 1 });\n");
    refused(concat!(
        "function f(k: string): void {\n  const g = (): void => { (k as any)++; };\n",
        "  g();\n}\nf(\"1\");\n",
    ));
    // an annotation the widen marks but leaves holding its own type
    refused("let s: string | null = \"3\";\n(s as any)++;\nconsole.log(s);\n");
}

#[test]
fn an_update_through_an_assertion_reaches_a_union_and_an_outer_binding() {
    accepted("let k: string | number = \"5\";\n(k as any)++;\nconsole.log(k);\n");
    accepted("let o: { a: number } | null = { a: 1 };\n(o as any)++;\nconsole.log(o);\n");
    accepted(concat!(
        "function outer(): void {\n  let s: string = \"1\";\n",
        "  function inner(): void { (s as any)++; }\n  inner();\n  console.log(s);\n}\nouter();\n",
    ));
}

#[test]
fn an_update_through_a_view_tsc_refuses_as_a_conversion_is_accepted() {
    // tsc refuses `k as number` for a `string` `k` (2352: neither type
    // overlaps the other enough); the parser keeps only the outermost
    // asserted type, so this is accepted as `(k as unknown as number)++`
    // is, and steps `k` to 6
    accepted("let k: string = \"5\";\n(k as number)++;\nconsole.log(k);\n");
}

#[test]
fn an_update_through_an_assertion_steps_a_scalar_parameter() {
    accepted("function f(k: string): void { (k as any)++; }\nf(\"1\");\n");
    accepted("function f(k: boolean): any { return --(k as any); }\nf(true);\n");
    accepted(concat!(
        "function f(k: string, n: number): string {\n  (k as any)--;\n",
        "  return typeof k + n;\n}\nconsole.log(f(\"1\", 2));\n",
    ));
}

#[test]
fn an_update_of_a_const_is_its_runtime_throw() {
    // the const-write pass rewrites the update in place, at the
    // declaring level too, to ToNumeric of the binding, then the throw
    let updates_left = |src: &str| {
        let tokens = crate::lexer::tokenize(src).expect(src);
        let mut ast = crate::parser::parse(src, &tokens).expect(src);
        crate::ast::rewrite_const_writes_in_functions(&mut ast);
        (ast.exprs.iter())
            .filter(|e| matches!(e, crate::ast::Expr::PostIncr { .. }))
            .count()
    };
    assert_eq!(updates_left("const k: string = \"5\";\n(k as any)++;\n"), 0);
    assert_eq!(updates_left("const k = 5;\n--k;\n"), 0);
    assert_eq!(updates_left("const k = 5n;\nk++;\n"), 0);
    assert_eq!(
        updates_left("function g(): void { const k = \"5\"; ++(k as any); }\n"),
        0
    );
    // a `for` / `for`-of head's own binding, one name or two
    assert_eq!(updates_left("for (const k of [5]) { (k as any)++; }\n"), 0);
    assert_eq!(updates_left("for (const k = 5; ; ) { k++; break; }\n"), 0);
    assert_eq!(
        updates_left("for (const k = 5, j = 6; ; ) { k++; --j; break; }\n"),
        0
    );
    // a block's own binding shadows the outer `let`
    assert_eq!(updates_left("let k = 0;\n{ const k = 1; k++; }\nk++;\n"), 1);
}

#[test]
fn an_update_through_an_assertion_steps_a_string_or_boolean_property() {
    accepted("const o = { s: \"5\", n: 1 };\n(o.s as any)++;\nconsole.log(o.s, o.n + 1);\n");
    accepted("let o = { b: true };\n--(o.b as any);\nconsole.log(o.b);\n");
    accepted("function f(): void { const o = { s: \"1\" }; ++(o.s as any); }\nf();\n");
    accepted("const o: { s: string } = { s: \"1\" };\n(o.s as any)++;\nconsole.log(o.s);\n");
    accepted("function f(x: { s: string }): void { (x.s as any)--; }\nf({ s: \"1\" });\n");
}

#[test]
fn an_update_through_an_assertion_of_a_property_an_accessor_serves_stays_refused() {
    let refused = |src: &str| {
        let tokens = crate::lexer::tokenize(src).expect(src);
        let mut ast = crate::parser::parse(src, &tokens).expect(src);
        crate::ast::desugar_classes(&mut ast);
        crate::ast::lift_arrow_fns(&mut ast);
        let e = crate::check::check_with_types(&ast)
            .map(|_| ())
            .expect_err(src);
        assert!(
            e.contains("post-increment requires a number target, got String"),
            "{e}\n{src}"
        );
    };
    let pair = concat!(
        "class G {\n  _s: string = \"5\";\n  get s(): string { return this._s; }\n",
        "  set s(v: string) { this._s = v; }\n}\n",
    );
    refused(&format!(
        "{pair}const g = new G();\n(g.s as any)++;\nconsole.log(g._s);\n"
    ));
    // a field of the same name elsewhere is reached by name too
    refused(&format!(
        "{pair}const o = {{ s: \"1\" }};\n(o.s as any)++;\nconsole.log(o.s);\n"
    ));
    refused(concat!(
        "class H {\n  static _s: string = \"5\";\n  static get s(): string { return H._s; }\n",
        "  static set s(v: string) { H._s = v; }\n}\n(H.s as any)++;\nconsole.log(H._s);\n",
    ));
    // a subclass's accessor over a base class's field
    refused(concat!(
        "class F { s: string = \"5\"; }\nclass K extends F {\n  _t: string = \"7\";\n",
        "  get s(): string { return this._t; }\n  set s(v: string) { this._t = v; }\n}\n",
        "const f: F = new K();\n(f.s as any)++;\nconsole.log(f.s);\n",
    ));
    refused(concat!(
        "let t: string = \"5\";\nconst o = { get s(): string { return t; }, ",
        "set s(v: string) { t = v; } };\n(o.s as any)++;\nconsole.log(t);\n",
    ));
}
