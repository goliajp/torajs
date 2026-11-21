//! Escape sinks a container type spells (`Set<any>`, `WeakMap<K, V>`,
//! `Array<any>`, a dictionary `__dict(K|V)`) and the holders handed a
//! `new` of one: the any side writes values of any kind into what it
//! takes out of such a container, so a typed array stored there must
//! lower with boxed slots, as one handed to an `any` slot does.
//!
//! Every seed here is escape-only: these faces are no number slot of
//! the program's, so none of them feeds the F64 fixpoint (a nested
//! `a?: number` face found under one would otherwise widen).

use super::super::container::canon_key_frozen;
use super::super::{Analysis, Scope, SlotKeyData, SlotKeyId};
use super::{STRUCT_NEST_CAP, holds_undefined_number, is_any_face, split_inst_args};
use crate::ast::{Expr, ExprId};
use crate::ssa::id_hash::HashMap;

/// The face a container annotation spells for what it holds.
pub(super) enum NewFace {
    /// `Set<V>` / `ReadonlySet<V>` / `WeakSet<V>`: each element is a V.
    Elems(String),
    /// `Array<V>` / `ReadonlyArray<V>`, respelled `V[]`.
    Array(String),
    /// `WeakMap<K, V>` whose value face is not `number`.
    Whole,
    /// `__dict(K|V)` (`Record<K, V>`, an index signature): each value,
    /// read by a dynamic key or by a dot, is a V.
    Dict(String),
}

pub(super) fn new_face(ann: &str) -> Option<NewFace> {
    let t = crate::ast::type_ann::nullish::strip_nullish(ann.trim());
    if let Some(inner) = t.strip_prefix("__dict(").and_then(|r| r.strip_suffix(')')) {
        let args = split_inst_args(inner);
        return Some(NewFace::Dict(args.get(1)?.trim().to_string()));
    }
    let generic = |head: &str| {
        t.strip_prefix(head)
            .and_then(|r| r.strip_prefix('<'))
            .and_then(|r| r.strip_suffix('>'))
            .map(str::trim)
    };
    if let Some(v) = ["Set", "ReadonlySet", "WeakSet"]
        .into_iter()
        .find_map(generic)
    {
        return Some(NewFace::Elems(v.to_string()));
    }
    if let Some(v) = ["Array", "ReadonlyArray"].into_iter().find_map(generic) {
        return Some(NewFace::Array(format!("{v}[]")));
    }
    let v = generic("WeakMap")?;
    (split_inst_args(v)
        .get(1)
        .is_none_or(|v| v.trim() != "number"))
    .then_some(NewFace::Whole)
}

/// A face with no field or element any side to descend into
/// (`number`, `string[]`).
fn scalar_face(v: &str) -> bool {
    let base = v.trim().trim_end_matches("[]");
    matches!(base, "number" | "string" | "boolean" | "bigint" | "symbol")
}

/// The dictionary faces met during the walk, seeded once the alias
/// classes are joined (each value point of a dictionary is its
/// element point and every field point of its class).
#[derive(Default)]
pub(in super::super) struct DictFaces(Vec<(SlotKeyId, String, Vec<String>, bool)>);

impl Analysis<'_> {
    /// Seed the face `ann` (one of [`new_face`]) spells on `key`. A set
    /// or array face already on `path` stops the descent; a dictionary
    /// face is only noted here, and its rounds below stop at the
    /// nesting cap.
    pub(super) fn seed_new_sink(
        &mut self,
        key: SlotKeyId,
        (ann, face): (&str, NewFace),
        path: &mut Vec<String>,
        holders: bool,
    ) {
        if !matches!(face, NewFace::Dict(_)) && path.iter().any(|p| p == ann) {
            return;
        }
        let n_seeds = self.seeds.len();
        path.push(ann.to_string());
        match face {
            NewFace::Whole => self.escape_only_seeds.push(key),
            NewFace::Array(arr) => self.seed_any_face_on_path(key, &arr, path, true, holders),
            NewFace::Elems(v) if !holds_undefined_number(&v) => {
                let ek = self.keys.elem(key);
                self.seed_any_face_on_path(ek, &v, path, true, holders);
            }
            NewFace::Dict(v) if is_any_face(&v) => self.escape_only_seeds.push(key),
            NewFace::Dict(v) if !holds_undefined_number(&v) && !scalar_face(&v) => {
                (self.faces.dicts.0).push((key, v, path.clone(), holders))
            }
            NewFace::Elems(_) | NewFace::Dict(_) => {}
        }
        path.pop();
        self.seeds.truncate(n_seeds);
    }

    /// A holder handed `new Map<K, V>()`, `new Set<V>()`, `new
    /// WeakMap<K, V>()` or `new WeakSet<V>()` takes the faces the type
    /// arguments spell, as a slot annotated so does. `bare`: the holder
    /// has no annotation of its own, where a `new Map()` with no type
    /// arguments is checked as `Map<any, any>`, so what is stored into
    /// it escapes; the Map's own class keeps its lane.
    ///
    /// The entries the constructor is handed (§24.1.1.1, §24.2.2.1) are
    /// the ones the holder then holds: a Set's elements, a Map's `[k,
    /// v]` pair elements, join the holder's element class.
    pub(in super::super) fn seed_new_face(
        &mut self,
        dst: SlotKeyId,
        value: ExprId,
        bare: bool,
        scope: &Scope,
    ) {
        let ast = self.ast;
        let mut v = value;
        while let Expr::As { expr, .. } = ast.get_expr(v) {
            v = *expr;
        }
        let Expr::New {
            class_name,
            type_args,
            args,
        } = ast.get_expr(v)
        else {
            return;
        };
        if !matches!(class_name.as_str(), "Map" | "WeakMap" | "Set" | "WeakSet") {
            return;
        }
        if !type_args.is_empty() {
            let ann = format!("{class_name}<{}>", type_args.join("|"));
            let n_seeds = self.seeds.len();
            self.seed_any_face_on_path(dst, &ann, &mut Vec::new(), true, true);
            self.seeds.truncate(n_seeds);
        } else if bare && class_name == "Map" {
            self.escape_only_seeds.push(self.keys.elem(dst));
        }
        if let Some(&a0) = args.first()
            && let Some(ak) = self.container_key_of(a0, scope)
        {
            let mut entries = self.keys.elem(ak);
            if matches!(class_name.as_str(), "Map" | "WeakMap") {
                entries = self.keys.elem(entries);
            }
            self.nested_unions.push((self.keys.elem(dst), entries));
        }
    }

    /// Seed the dictionary faces the walk met, now that the classes are
    /// joined: every field point of a dictionary's class takes the value
    /// face, next to its element point. A recursive value type re-enters
    /// here one dictionary level deeper each round, until the nesting
    /// cap demotes the whole point.
    pub(in super::super) fn seed_dict_faces(&mut self) {
        while !self.faces.dicts.0.is_empty() {
            let pending = std::mem::take(&mut self.faces.dicts.0);
            let mut fields: HashMap<SlotKeyId, Vec<SlotKeyId>> = HashMap::default();
            for i in 0..self.keys.len() {
                let k = SlotKeyId::from_index(i);
                if let SlotKeyData::Field(x, name) = self.keys.data(k)
                    && !self.keys.dunder(name)
                {
                    let cx = canon_key_frozen(&self.uf, &self.keys, x);
                    fields.entry(cx).or_default().push(k);
                }
            }
            let n_seeds = self.seeds.len();
            for (key, v, mut path, holders) in pending {
                let cls = canon_key_frozen(&self.uf, &self.keys, key);
                let mut points = vec![self.keys.elem(key)];
                points.extend(fields.get(&cls).into_iter().flatten());
                for p in points {
                    self.seed_dict_point(p, &v, &mut path, holders);
                }
            }
            self.seeds.truncate(n_seeds);
        }
    }

    /// One value point of a dictionary whose value face is `v`. A named
    /// type already on the path is entered again: the point is another
    /// object than the one the outer visit seeded.
    fn seed_dict_point(&mut self, p: SlotKeyId, v: &str, path: &mut Vec<String>, holders: bool) {
        if path.len() >= STRUCT_NEST_CAP {
            self.escape_only_seeds.push(p);
            return;
        }
        let named = super::super::alias::named_ref(v)
            .filter(|(b, depth)| *depth == 0 && path.iter().any(|q| q == *b))
            .and_then(|(b, _)| self.struct_fields(b));
        match named {
            Some(fields) => {
                path.push(v.to_string());
                self.seed_field_faces(p, &fields, path, holders);
                path.pop();
            }
            None => self.seed_any_face_on_path(p, v, path, true, holders),
        }
    }

    /// `Object.values(o)` / `Object.entries(o)` hand the any side the
    /// values `o` holds.
    pub(in super::super) fn seed_values_arg(&mut self, args: &[ExprId], scope: &Scope) {
        if let Some(&a0) = args.first()
            && let Some(rk) = self.container_key_of(a0, scope)
        {
            self.escape_only_seeds.push(rk);
        }
    }
}

#[cfg(test)]
mod tests {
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
        let src =
            format!("{ARRS}try {{ throw n; }} catch (e) {{ console.log(e); }}\nconsole.log(d);");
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
}
