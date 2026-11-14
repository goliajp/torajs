fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check(&ast).map(|_| ())
}

const N: &str = "class N { x = 1; sum(): number { return this.x + 100; } }\n";

fn refused(body: &str) {
    let src = format!("{N}{body}");
    assert!(check_src(&src).is_err(), "{src} must be refused");
}

fn accepted(body: &str) {
    let src = format!("{N}{body}");
    let r = check_src(&src);
    assert!(r.is_ok(), "{src}: {r:?}");
}

#[test]
fn a_class_without_a_method_the_target_declares_is_refused() {
    let p = "class P { x = 1; local(): number { return 0; } }\n";
    refused(&format!("{p}const n: N = new P();\n"));
    refused(&format!(
        "{p}function rd(v: N): number {{ return v.sum(); }}\nrd(new P());\n"
    ));
    refused(&format!(
        "{p}function mk(): N {{ return new P(); }}\nmk();\n"
    ));
    refused(&format!("{p}const a: N[] = [new P()];\n"));
    refused(&format!("{p}let m: N | null = null;\nm = new P();\n"));
    // an array of a class type takes elements as the class does
    refused(&format!("{p}const a: N[] = [];\na.push(new P());\n"));
    refused(&format!(
        "{p}const a: N[] = [];\na.push(new N(), new P());\n"
    ));
    refused(&format!(
        "{p}const a: N[] = [new N()];\na.unshift(new P());\n"
    ));
    refused(&format!("{p}const a: N[] = [new N()];\na[0] = new P();\n"));
}

#[test]
fn a_class_with_every_method_the_target_declares_is_admitted() {
    // its own method, an inherited one, a field of the name, a
    // subclass, and a name every object inherits from Object.prototype
    accepted("class P { x = 1; sum(): number { return 1; } }\nconst n: N = new P();\n");
    accepted(
        "class B { x = 1; sum(): number { return 2; } }\nclass P extends B {}\n\
         const n: N = new P();\n",
    );
    accepted("class P { x = 1; sum = (): number => 5; }\nconst n: N = new P();\n");
    accepted("class P extends N { y = 2; }\nconst n: N = new P();\n");
    accepted(
        "class Q { x = 1; toString(): string { return \"q\"; } }\n\
         class P { x = 1; }\nconst q: Q = new P();\n",
    );
}

#[test]
fn a_class_holding_the_fields_in_another_order_is_admitted() {
    let p = "class P { y = 7; x = 2; sum(): number { return this.x; } }\n";
    accepted(&format!("{p}const n: N = new P();\n"));
    accepted(&format!("{p}const a: N[] = [new P()];\na.push(new P());\n"));
    accepted(&format!(
        "{p}function rd(v: N): number {{ return v.sum(); }}\nrd(new P());\n"
    ));
    accepted(&format!(
        "{p}function mk(): N {{ return new P(); }}\nmk();\n"
    ));
    accepted(&format!(
        "{p}class H {{ n: N = new N(); }}\nnew H().n = new P();\n"
    ));
    accepted(&format!("{p}let m: N | null = null;\nm = new P();\n"));
    accepted(&format!(
        "{p}const ps: (P | null)[] = [null];\nconst ns: (N | null)[] = ps;\n"
    ));
    accepted(
        "const o: { y: number; x: number; sum(): number } = { y: 1, x: 2, sum(): number { return 3; } };\nconst n: N = o;\n",
    );
    // an alias of an array or a field of such a class: noted both ways
    let ab = "class A { x = 1; y = 2; }\nclass B { y = 3; x = 4; }\n";
    accepted(&format!("{ab}const bs: B[] = [];\nconst as_: A[] = bs;\n"));
    accepted(&format!(
        "{ab}class H {{ a: A = new A(); }}\nclass HB {{ a: B = new B(); }}\nconst h: H = new HB();\n"
    ));
    // an alias of an object type's elements has no reverse crossing
    // to read a stored instance of the class by name
    refused("const os: { y: number; x: number; sum(): number }[] = [];\nconst ns: N[] = os;\n");
    // a field of another type is still refused
    refused("class P { y = 7; x = \"2\"; sum(): number { return 1; } }\nconst n: N = new P();\n");
}

#[test]
fn a_method_named_with_a_double_underscore_is_a_member() {
    // TS2741: `a__b` is missing in `P`
    let g = "class G { x = 1; a__b(): number { return 1; } }\n";
    refused(&format!("{g}class P {{ x = 1; }}\nconst g: G = new P();\n"));
    accepted(&format!(
        "{g}class P {{ x = 1; a__b(): number {{ return 2; }} }}\nconst g: G = new P();\n"
    ));
    // `G__a`'s `b` is spelled as `G`'s `a__b` would be
    refused(
        "class G { x = 1; }\nclass G__a { x = 1; b(): number { return 1; } }\n\
         class P { x = 1; }\nconst g: G__a = new P();\n",
    );
}

#[test]
fn an_accessor_the_target_declares_is_a_member() {
    // TS2741: `total` is missing in `P`
    refused(
        "class G { x = 1; get total(): number { return 1; } }\n\
         class P { x = 1; }\nconst g: G = new P();\n",
    );
    refused(
        "class G { x = 1; set total(v: number) {} }\n\
         class P { x = 1; }\nconst g: G = new P();\n",
    );
    accepted(
        "class G { x = 1; get total(): number { return 1; } }\n\
         class P { x = 1; get total(): number { return 2; } }\nconst g: G = new P();\n",
    );
    accepted(
        "class G { x = 1; get total(): number { return 1; } }\n\
         class P { x = 1; total = 2; }\nconst g: G = new P();\n",
    );
}

#[test]
fn the_method_under_symbol_iterator_is_a_member() {
    // TS2741: `[Symbol.iterator]` is missing in `P`
    let src = format!(
        "{N}class G {{ x = 1; [Symbol.iterator]() {{}} }}\n\
         class P {{ x = 1; }}\nconst g: G = new P();\n"
    );
    let err = check_src(&src).expect_err("must be refused");
    let line = "property `[Symbol.iterator]` is missing in class `P` but required in class `G`";
    assert!(err.contains(line), "{err}");
}

#[test]
fn a_private_or_protected_member_is_nominal() {
    // TS2322: separate declarations of a private property
    refused("class G { private x = 1; }\nclass P { private x = 1; }\nconst g: G = new P();\n");
    refused("class G { protected x = 1; }\nclass P { protected x = 1; }\nconst g: G = new P();\n");
    // TS2322: private in one type but not in the other
    refused("class G { x = 1; }\nclass P { private x = 1; }\nconst g: G = new P();\n");
    refused("class G { private x = 1; }\nclass P { x = 1; }\nconst g: G = new P();\n");
    // one declaration both share, and a private member only the
    // source has
    accepted(
        "class B { private x = 1; }\nclass G extends B { y = 1; }\n\
         class P extends B { y = 2; }\nconst g: G = new P();\n",
    );
    accepted("class G { y = 1; }\nclass P { y = 1; private z = 2; }\nconst g: G = new P();\n");
}

#[test]
fn generic_twins_compare_by_their_methods() {
    let a = "class A<T> { v: T; constructor(v: T) { this.v = v; } get(): T { return this.v; } }\n";
    let b = |m: &str| {
        format!(
            "class B<T> {{ v: T; constructor(v: T) {{ this.v = v; }} {m}(): T {{ return this.v; }} }}\n"
        )
    };
    accepted(&format!(
        "{a}{}const x: A<number> = new B<number>(3);\n",
        b("get")
    ));
    refused(&format!(
        "{a}{}const x: A<number> = new B<number>(3);\n",
        b("other")
    ));
}

/// The crossings a check of `src` notes.
fn crossings(src: &str) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    super::begin_round();
    let r = check_src(src);
    assert!(r.is_ok(), "{src}: {r:?}");
    super::NOTES.with(|n| n.borrow().crossings.clone())
}

#[test]
fn classes_that_never_cross_note_nothing() {
    let h = "class N { a = 1; y = 2; }\nclass P { y = 3; a = 4; }\n";
    let bodies = [
        "const p = new P();\nconst n = new N();\nconsole.log(p.a, n.a);\n",
        "function f(n: N): number { return n.a; }\nfunction g(p: P): number { return p.a; }\nconsole.log(f(new N()), g(new P()));\n",
        "const ns: N[] = [new N()];\nconst ps: P[] = [new P()];\nns.push(new N());\nconsole.log(ns.length + ps.length);\n",
        // a union takes a value as the member it is
        "const u: N | P = new P();\nconsole.log(u.a);\n",
        "function f(x: N | P): number { return x.a; }\nconsole.log(f(new P()), f(new N()));\n",
        "let m: N | P | null = null;\nm = new P();\nm = new N();\nconsole.log(m.a);\n",
        "const b = Math.random() > 2;\nconst v = b ? new N() : new P();\nconsole.log(v.a);\n",
        "const x: any = new P();\nconsole.log((x as N).a);\n",
    ];
    for b in bodies {
        let src = format!("{h}{b}");
        let c = crossings(&src);
        assert!(c.is_empty(), "{src}: {c:?}");
    }
    // a member the value only crosses into is still noted
    let c = crossings(&format!(
        "{h}const u: N | string = new P();\nconsole.log(u);\n"
    ));
    assert_eq!(c.get("N").map(|s| s.contains("P")), Some(true), "{c:?}");
}

/// The classes the round notes an `any` value behind.
fn any_behind(body: &str) -> Vec<String> {
    let src = format!("{N}const v: any = JSON.parse(\"1\");\n{body}");
    let c = crossings(&src);
    let any = |fs: &std::collections::BTreeSet<String>| fs.contains("{any}");
    (c.iter().filter(|(_, fs)| any(fs)))
        .map(|(c, _)| c.clone())
        .collect()
}

#[test]
fn an_any_value_in_a_class_typed_field_is_noted_behind_the_class() {
    let p = "const p = { h: v };\n";
    assert_eq!(any_behind(&format!("{p}const b: {{ h: N }} = p;\n")), ["N"]);
    // a nullable class field keeps the layout refusal when the source is
    // written in the same body
    let nested = "const b: { o: { h: N | null } } = { o: p };\n";
    refused(&format!("const v: any = JSON.parse(\"1\");\n{p}{nested}"));
    assert_eq!(any_behind("const b: { h: N } = v;\n"), ["N"]);
    let rd = "function rd(o: { h: N }): number { return o.h.x; }\nrd(p);\n";
    assert_eq!(any_behind(&format!("{p}{rd}")), ["N"]);
    // a class binding holds an `any` value as it is, read where it is bound
    assert!(any_behind("const n: N = v;\nconsole.log(n.x);\n").is_empty());
    assert!(any_behind("const n = new N();\nconsole.log(n.sum());\n").is_empty());
}

#[test]
fn an_any_value_reaches_the_class_through_an_alias_or_an_interface() {
    let p = "const p = { h: v };\n";
    let behind = |b: &str| any_behind(&format!("{p}{b}"));
    let r = "type R = { h: N };\n";
    let i = "interface I { h: N }\n";
    assert_eq!(behind(&format!("{r}const b: R = p;\n")), ["N"]);
    assert_eq!(behind(&format!("{r}const b: R = v;\n")), ["N"]);
    assert_eq!(behind(&format!("{i}const b: I = p;\n")), ["N"]);
    assert_eq!(behind(&format!("{i}const b: I = v as any;\n")), ["N"]);
    assert_eq!(
        behind(&format!("{r}const b: {{ o: R }} = {{ o: p }};\n")),
        ["N"]
    );
    assert_eq!(behind(&format!("{r}const b: {{ o: R }} = v;\n")), ["N"]);
}
