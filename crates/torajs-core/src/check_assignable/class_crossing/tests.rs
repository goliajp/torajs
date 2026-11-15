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

/// The field-name sequences the round notes, with the fields their
/// receivers read by name (`None` for every field).
fn shapes(src: &str) -> Vec<(Vec<String>, Option<Vec<String>>)> {
    super::begin_round();
    let r = check_src(src);
    assert!(r.is_ok(), "{src}: {r:?}");
    let s = super::NOTES.with(|n| n.borrow().structs.clone());
    let names = |ks: &mut dyn Iterator<Item = &crate::ast::PropKey>| {
        ks.map(|k| k.to_string_lossy_owned()).collect::<Vec<_>>()
    };
    (s.iter())
        .map(|(k, c)| {
            let fields = match c {
                super::Crossed::All => None,
                super::Crossed::Fields(f) => Some(names(&mut f.iter())),
            };
            (names(&mut k.iter()), fields)
        })
        .collect()
}

fn seq(ks: &[&str]) -> Vec<String> {
    ks.iter().map(|k| k.to_string()).collect()
}

#[test]
fn an_object_whose_field_is_any_into_a_typed_field_is_noted_by_names() {
    let mkh = "function mkh(): { b: any } { return { b: JSON.parse(\"1\") }; }\n";
    let got = shapes(&format!(
        "{mkh}const q: {{ b: {{ k: number }} }} = mkh();\n"
    ));
    let want = vec![(seq(&["b"]), Some(seq(&["b"]))), (seq(&["k"]), None)];
    assert_eq!(got, want);
    // the other way: a typed field read through an `any` field
    let rev = "const t = { n: Number(\"5\") };\nconst o: { n: any } = t;\n";
    assert_eq!(shapes(rev), vec![(seq(&["n"]), Some(seq(&["n"])))]);
}

#[test]
fn a_literal_stored_in_the_slot_layout_notes_only_what_it_holds() {
    let lit = "const q: { b: { k: number }; n: any } = { b: { k: 1 }, n: 1 };\n";
    assert!(shapes(lit).is_empty());
    assert_eq!(exempt_count(lit), 1);
    let num = "const q: { b: number } = { b: JSON.parse(\"1\") };\n";
    assert!(shapes(num).is_empty());
    // an object it holds is compared as any other value is
    let held = format!("{MKH}const w: {{ p: {{ b: {{ k: number }} }} }} = {{ p: mkh() }};\n");
    let want = vec![(seq(&["b"]), Some(seq(&["b"]))), (seq(&["k"]), None)];
    assert_eq!(shapes(&held), want);
    // a literal with a spread member is laid out on its own
    let spread = format!("{MKH}const q: {{ b: {{ k: number }} }} = {{ ...mkh() }};\n");
    assert!(!shapes(&spread).is_empty());
}

const MKH: &str = "function mkh(): { b: any } { return { b: JSON.parse(\"1\") }; }\n";

#[test]
fn only_the_literals_own_comparison_skips_its_note() {
    use crate::ast::{Expr, ExprId, PropKey};
    use crate::check::Type;
    let src = "const o = { p: 1 };\n";
    let tokens = crate::lexer::tokenize(src).unwrap();
    let ast = crate::parser::parse(src, &tokens).unwrap();
    let lit = (0..ast.exprs.len() as u32)
        .map(ExprId)
        .find(|&e| matches!(ast.get_expr(e), Expr::ObjectLit { .. }))
        .unwrap();
    let st = |n: &str, t: Type| Type::Struct(vec![(PropKey::from(n), t)].into());
    let b = PropKey::from("b");
    let inner = st("k", Type::Number);
    let (to_f, from_f) = ([(b.clone(), inner.clone())], [(b.clone(), Type::Any)]);
    let slot = st("b", inner.clone());
    // a value the literal holds (`{ b: any }`), and the literal itself
    let held = st("b", Type::Any);
    let own = st("p", held.clone());
    let own_f = [(PropKey::from("p"), held.clone())];
    let noted = |from: &Type| {
        super::begin_round();
        let site = crate::check_assignable::lit_pin::LitSite::LetAnnotated;
        let from_fields: &[(PropKey, Type)] = if from == &own { &own_f } else { &from_f };
        super::literal_scope(&ast, site, (lit, &own), || {
            super::between((&slot, from), (&to_f[..], from_fields), || {
                let pair = (&inner, &Type::Any);
                super::note_struct_field((&to_f[..], &from_f[..]), &b, pair, &Type::clone);
            })
        });
        super::NOTES.with(|n| n.borrow().structs.contains_key(&vec![b.clone()]))
    };
    // a dictionary slot compares the held value with no enclosing
    // object comparison: it is noted although it is the outermost one
    assert!(noted(&held));
    assert!(!noted(&own));
}

#[test]
fn a_class_typed_field_notes_its_container_only() {
    let src = format!("class K {{ k = 1; }}\n{MKH}const q: {{ b: K }} = mkh();\n");
    assert_eq!(shapes(&src), vec![(seq(&["b"]), Some(seq(&["b"])))]);
}

#[test]
fn a_quiet_comparison_leaves_no_shape() {
    use crate::check::Type;
    super::begin_round();
    let to = [(crate::ast::PropKey::from("n"), Type::Any)];
    let from = [(crate::ast::PropKey::from("n"), Type::Number)];
    let name = crate::ast::PropKey::from("n");
    let pair = (&Type::Any, &Type::Number);
    super::quiet(|| super::note_struct_field((&to, &from), &name, pair, &Type::clone));
    assert!(super::NOTES.with(|n| n.borrow().structs.is_empty()));
    super::note_struct_field((&to, &from), &name, pair, &Type::clone);
    assert!(super::NOTES.with(|n| !n.borrow().structs.is_empty()));
}

fn exempt_count(src: &str) -> usize {
    super::begin_round();
    let r = check_src(src);
    assert!(r.is_ok(), "{src}: {r:?}");
    super::NOTES.with(|n| n.borrow().exempt.ids.len())
}

const P: &str = "type P = { b: { k: number } };\nconst n: any = JSON.parse(\"5\");\n";
const Q: &str = "type Q = { b: number };\nconst n: any = JSON.parse(\"5\");\n";

#[test]
fn a_pushed_literal_is_a_cell_of_its_own_layout() {
    let want = vec![(seq(&["b"]), Some(seq(&["b"])))];
    for m in ["push", "unshift"] {
        let src = format!("{Q}const xs: Q[] = [];\nxs.{m}({{ b: n }});\n");
        assert_eq!(shapes(&src), want);
        assert_eq!(exempt_count(&src), 0);
    }
    // where the literal is built in the slot's layout it is kept as
    // exempt, for the lowering to answer for
    let held = format!("{Q}const q: Q = {{ b: n }};\n");
    assert!(shapes(&held).is_empty());
    assert_eq!(exempt_count(&held), 1);
}

#[test]
fn a_cast_between_object_types_is_noted_by_names() {
    let want = vec![(seq(&["b"]), Some(seq(&["b"]))), (seq(&["k"]), None)];
    let src = format!("{P}{MKH}const q = mkh() as P;\n");
    assert_eq!(shapes(&src), want);
    // a literal cast to a type's name is built in that type's layout
    let lit = format!("{Q}const q = {{ b: n }} as Q;\n");
    assert!(shapes(&lit).is_empty());
    assert_eq!(exempt_count(&lit), 1);
    // and one cast to a type written out is not
    let inline = format!("{Q}const q = {{ b: n }} as {{ b: number }};\n");
    assert_eq!(shapes(&inline), vec![(seq(&["b"]), Some(seq(&["b"])))]);
    assert_eq!(exempt_count(&inline), 0);
}

#[test]
fn a_literal_whose_field_the_lowering_cannot_store_in_the_slot_is_noted() {
    let want = vec![(seq(&["b"]), Some(seq(&["b"]))), (seq(&["k"]), None)];
    // an `any` value into an object slot is cast only where the
    // lowering finds the slot's annotation
    let obj = format!("{P}const q: P = {{ b: n }};\n");
    assert_eq!(shapes(&obj), want);
    assert_eq!(exempt_count(&obj), 0);
    let ret = format!("{P}function mk(): P {{ return {{ b: n }}; }}\nmk();\n");
    assert_eq!(exempt_count(&ret), 0);
    // a function value never crosses into or out of an `any` slot
    let fns = [
        (
            "function inc(x: number): number { return x + 1; }\nconst o: { f: any } = { f: inc };\n",
            seq(&["f"]),
        ),
        (
            "const g: any = JSON.parse(\"1\");\nconst o: { f: () => number } = { f: g };\n",
            seq(&["f"]),
        ),
        (
            "type T = { f: any; y: number };\nconst o: T = { f: (s: string): string => s, y: 1 };\n",
            seq(&["f", "y"]),
        ),
    ];
    for (src, key) in fns {
        assert_eq!(shapes(src), vec![(key, Some(seq(&["f"])))], "{src}");
        assert_eq!(exempt_count(src), 0, "{src}");
    }
    // nor does a string into an `any` slot (a view is stored unboxed)
    let s = "const o: { v: any } = { v: \"ab\".slice(1) };\n";
    assert_eq!(exempt_count(s), 0);
    // a number into an `any` slot is boxed as the literal is built
    let num = "const o: { v: any } = { v: 1 };\n";
    assert!(shapes(num).is_empty());
    assert_eq!(exempt_count(num), 1);
}
