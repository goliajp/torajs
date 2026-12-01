use super::super::super::{SlotKey, WidthTable, analyze};
use crate::{lexer, parser};
use std::collections::HashMap;

fn table(src: &str) -> WidthTable {
    let tokens = lexer::tokenize(src).expect("lex");
    let ast = parser::parse(src, &tokens).expect("parse");
    let (r, d) = (HashMap::default(), HashMap::default());
    analyze(&ast, &r, &d, &HashMap::default(), &HashMap::default())
}

fn escaped(src: &str, names: &[&str]) -> Vec<bool> {
    let t = table(src);
    (names.iter())
        .map(|n| t.slot_escapes_any(&SlotKey::Global((*n).into())))
        .collect()
}

const ARRS: &str = "const n: number[] = [1];\nconst d: number[] = [2];\n";

#[test]
fn unannotated_holder_of_a_new_map_takes_the_annotated_faces() {
    // `Map<K, number[]>` escapes as that annotation does
    let src = format!(
        "{ARRS}const m = new Map<string, any>();\nm.set(\"a\", n);\nconst q = new Map<string, number[]>();\nq.set(\"b\", d);\nconst c: number[] = [3];\nconst r = new Map<string, number>();\nr.set(\"c\", c.length);"
    );
    assert_eq!(escaped(&src, &["n", "d", "c"]), [true, true, false]);
}

#[test]
fn late_assigned_and_field_holders_of_a_new_map_escape() {
    let src = format!(
        "{ARRS}let m;\nm = new Map<string, any>();\nm.set(\"a\", n);\nconst o = {{ p: null as any }};\no.p = new Map<string, any>();\no.p.set(\"b\", d);"
    );
    assert_eq!(escaped(&src, &["n", "d"]), [true, true]);
}

#[test]
fn bare_new_map_escapes_what_it_stores_only_without_an_annotation() {
    let src = format!(
        "{ARRS}const m = new Map();\nm.set(\"a\", n);\nconst q: Map<string, number> = new Map();\nq.set(\"b\", d.length);"
    );
    let t = table(&src);
    let esc = |k: SlotKey| t.slot_escapes_any(&k);
    let g = |n: &str| SlotKey::Global(n.into());
    let got = [
        esc(g("n")),
        esc(g("d")),
        esc(g("m")),
        esc(SlotKey::Elem(Box::new(g("q")))),
    ];
    assert_eq!(got, [true, false, false, false]);
}

#[test]
fn weak_map_and_set_faces_escape_their_values() {
    let src = format!(
        "{ARRS}const k = {{}};\nconst w = new WeakMap<object, any>();\nw.set(k, n);\nconst s: Set<any> = new Set();\ns.add(d);"
    );
    assert_eq!(escaped(&src, &["n", "d"]), [true, true]);
}

#[test]
fn set_of_arrays_and_weak_map_of_numbers_stay_typed() {
    let src = format!(
        "{ARRS}const s: Set<number[]> = new Set();\ns.add(n);\nconst k = {{}};\nconst w = new WeakMap<object, number>();\nw.set(k, 1);\nconst e: number[] = d;"
    );
    assert_eq!(escaped(&src, &["n", "d"]), [false, false]);
}

#[test]
fn generic_array_of_any_escapes_like_any_array() {
    let src = format!(
        "{ARRS}const xs: Array<any> = [];\nxs.push(n);\nconst ys: ReadonlyArray<number[]> = [d];"
    );
    assert_eq!(escaped(&src, &["n", "d"]), [true, false]);
}

#[test]
fn record_of_any_escapes_dot_and_index_writes() {
    let src = format!(
        "{ARRS}const k = \"c\";\nconst r: Record<string, any> = {{}};\nr.c = n;\nconst q: Record<string, any> = {{}};\nq[k] = d;"
    );
    assert_eq!(escaped(&src, &["n", "d"]), [true, true]);
}

#[test]
fn record_of_a_struct_escapes_its_any_field_only() {
    let src = format!(
        "{ARRS}const r: Record<string, {{ v: any; w: number[] }}> = {{}};\nr.c = {{ v: n, w: d }};"
    );
    assert_eq!(escaped(&src, &["n", "d"]), [true, false]);
}

#[test]
fn record_of_arrays_stays_typed() {
    let src = format!("{ARRS}const r: Record<string, number[]> = {{}};\nr.c = n;");
    assert_eq!(escaped(&src, &["n"]), [false]);
}

#[test]
fn recursive_dictionary_escapes_outer_and_inner_any_fields() {
    let src = format!(
        "{ARRS}const k = \"c\";\ninterface N1 {{ kids: Record<string, N1>; data: any }}\nconst root: N1 = {{ kids: {{}}, data: null }};\nroot.data = n;\nroot.kids[k] = {{ kids: {{}}, data: d }};"
    );
    assert_eq!(escaped(&src, &["n", "d"]), [true, true]);
}

#[test]
fn deep_recursive_dictionary_settles() {
    let src = format!(
        "{ARRS}const k = \"c\";\ninterface T {{ kids: Record<string, T>; data: any }}\nconst root: T = {{ kids: {{}}, data: null }};\nroot.kids[k].kids[k].kids[k].kids[k].kids[k].kids[k].kids[k].data = n;\nconst e: number[] = d;"
    );
    assert_eq!(escaped(&src, &["n", "d"]), [true, false]);
}

#[test]
fn thrown_container_escapes() {
    let src = format!("{ARRS}try {{ throw n; }} catch (e) {{ console.log(e); }}\nconsole.log(d);");
    assert_eq!(escaped(&src, &["n", "d"]), [true, false]);
}

#[test]
fn object_values_argument_escapes() {
    let src = format!(
        "{ARRS}const o = {{ f: n }};\nconsole.log(Object.values(o));\nconst p = {{ f: d }};\nconsole.log(Object.keys(p));"
    );
    assert_eq!(escaped(&src, &["n", "d"]), [true, false]);
}

#[test]
fn cast_to_a_record_of_any_escapes() {
    let src = format!(
        "{ARRS}const o = {{ c: n }};\nconsole.log(o as Record<string, any>);\nconst p = {{ c: d }};\nconsole.log(p as {{ c: number[] }});"
    );
    assert_eq!(escaped(&src, &["n", "d"]), [true, false]);
}

#[test]
fn constructor_entries_join_the_holder() {
    let src = format!(
        "{ARRS}const c: number[] = [3];\nconst k = \"c\";\nconst m: Map<string, any> = new Map<string, any>([[k, n]]);\nconst s = new Set<any>([d]);\nconst w = new WeakMap<object, any>([[{{}}, c]]);"
    );
    assert_eq!(escaped(&src, &["n", "d", "c"]), [true, true, true]);
}

#[test]
fn constructor_entries_of_a_typed_holder_stay_typed() {
    let src = format!(
        "{ARRS}const k = \"c\";\nconst m = new Map<string, number>([[k, 1.5]]);\nconst s = new Set<number[]>([n]);\nconst e: number[] = d;"
    );
    assert_eq!(escaped(&src, &["n", "d"]), [false, false]);
}

#[test]
fn new_faces_never_seed_the_number_table() {
    let src = "const s = new Set<{ a?: number }>();\nconst o = { a: 1 };\ns.add(o);\nconst r: Record<string, { b?: number }> = {};\nconst p = { b: 2 };\nr.c = p;";
    let t = table(src);
    let f = |o: &str, n: &str| {
        t.slot_is_f64(&SlotKey::Field(
            Box::new(SlotKey::Global(o.into())),
            n.into(),
        ))
    };
    assert_eq!([f("o", "a"), f("p", "b")], [false, false]);
}
