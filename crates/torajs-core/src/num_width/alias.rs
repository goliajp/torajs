//! D5 (ann-width RFC §5.4) — cyclic type-alias nominal hookups.
//!
//! A self-referential struct type can only be spelled through a named
//! alias (`type Item = { v: number; next: Item | null }`), so a write
//! like `c.next.v = 0.5` produces `Field(Field(slot, next), v)` keys
//! of unbounded depth — no slot-granular key set can cover them. The
//! field-width decision for a cyclic alias must therefore join at
//! *type* granularity, exactly like classes: every `class C` instance
//! shares one layout, and `nominal_unions` (container.rs) glues all
//! of them onto `self.keys.class(&C)`. Aliases have no constructor to
//! hook, so the gluing points are the annotation spellings instead:
//! let / param / ret annotations naming a cyclic alias, and named-type
//! fields whose annotation names one (the latter collapses the
//! recursion depth — `Field(Class(Item), next)` ∪ `Class(Item)` makes
//! every `c.next.…next.v` spelling canonicalize onto one point).
//!
//! `SlotKey::Class` is reused for aliases: classes desugar into the
//! same TypeDecl namespace (no name collision is possible) and the
//! semantics — nominal aggregation point of a named type — are
//! identical, so a separate variant would just split one mechanism
//! in two.
//!
//! Nominalized aliases: *cyclic* ones (their single reserved layout
//! is shared by every recursion depth) and generator *step* aliases
//! (`__step_<gen>`, §5.6 F3 — single synthesized producer, so the
//! nominal join loses no precision and the state machine's value
//! slot negotiates with every yielded expression). All other plain
//! aliases keep the D3 per-consuming-slot precision (widened twins
//! allow differently-classed slots of one spelling to carry
//! different widths).

use super::{Analysis, SlotKeyId};
use crate::ast::type_ann::alias::alias_target;
use crate::ast::type_ann::{array, kw};
use crate::ast::{Ast, Stmt};
use crate::ssa::id_hash::{HashMap, HashSet};

mod cycle;
use cycle::cyclic_alias_names;

/// Plain alias names whose field widths join at *type* granularity
/// (nominal, like classes): cyclic aliases (their single reserved
/// layout is shared by every recursion depth) plus generator step
/// aliases (`__step_<gen>` — synthesized with a single producer, the
/// state machine's yield returns, so nominal granularity loses no
/// precision; §5.6 F3). All other plain aliases keep the D3
/// per-consuming-slot precision.
pub(crate) fn nominal_alias_names(ast: &Ast) -> HashSet<String> {
    let mut out = cyclic_alias_names(ast);
    for stmt in &ast.stmts {
        if let Stmt::TypeDecl {
            name, type_params, ..
        } = stmt
            && type_params.is_empty()
            && name.starts_with("__step_")
        {
            out.insert(name.clone());
        }
    }
    // A method-bearing object literal's synthetic `__ObjLit%<n>`
    // TypeDecl (ast/objlit_nominal.rs) has a single producer — the
    // literal itself — so the nominal join loses no precision, same
    // rationale as `__step_`. Without the join the TypeDecl parse
    // keeps static widths while the literal's layout takes the method
    // fns' analyzed widths, splitting one logical type into twin sids:
    // `is_objlit_method_slot` then misses (receiver never pushed), and
    // a sibling `this.m()` reads the ret off the wrong register lane.
    out.extend(ast.objlit_method_fields.keys().cloned());
    // An interface whose members are reached through witness slots has
    // one signature per slot, so every value of it agrees on one layout.
    out.extend(ast.iface_slots.witnesses.keys().cloned());
    out
}

/// Maximal identifier runs in an annotation spelling.
fn ident_tokens(ann: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = ann.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < bytes.len() {
                let d = bytes[i] as char;
                if d.is_ascii_alphanumeric() || d == '_' || d == '$' || d == '%' {
                    i += 1;
                } else {
                    break;
                }
            }
            out.push(&ann[start..i]);
        } else {
            i += 1;
        }
    }
    out
}

/// `(name, array depth)` when an annotation spelling is a plain named
/// reference: optionally null-unioned — the parser normalizes
/// `T | null` to a `__null(T)` wrapper — and optionally
/// `[]`-suffixed per array layer (inside or outside the wrapper).
/// Raw `| null` / `| undefined` arms are also peeled in case an
/// un-normalized spelling reaches here. Anything richer (inline
/// objects, `__fn(..)`, multi-arm unions) returns None — the union is
/// skipped and the layout keeps its parse width, so a fract write
/// stays the loud assign-mismatch panic, never silent-wrong.
pub(super) fn named_ref(ann: &str) -> Option<(&str, usize)> {
    let mut base: Option<&str> = None;
    for arm in ann.split('|') {
        let t = arm.trim();
        if t == kw::NULL || t == kw::UNDEFINED {
            continue;
        }
        if base.is_some() {
            return None;
        }
        base = Some(t);
    }
    let mut t = base?;
    let mut depth = 0;
    loop {
        if let Some(inner) = crate::ast::type_ann::nullish::nullish_marker(t)
            .map(|(_, r)| r)
            .and_then(|r| r.strip_suffix(')'))
        {
            t = inner.trim();
        } else if let Some(inner) = array::suffix_array_elem(t) {
            t = inner.trim_end();
            depth += 1;
        } else {
            break;
        }
    }
    let mut chars = t.chars();
    let head = chars.next()?;
    if !(head.is_ascii_alphabetic() || head == '_' || head == '$') {
        return None;
    }
    if chars.all(crate::ast::desugar_names::is_name_char) {
        return Some((t, depth));
    }
    // Generic instantiation spelling `Head<...>` — the full text is
    // the nominal key (its own canonical annotation). The caller's
    // nominal-set gate decides whether it participates; built-in
    // generics (`Promise<T>`, `Map<K,V>`) never register there.
    if let Some(open) = t.find('<')
        && t.ends_with('>')
        && t[..open]
            .chars()
            .all(crate::ast::desugar_names::is_name_char)
    {
        return Some((t, depth));
    }
    None
}

impl<'a> Analysis<'a> {
    /// Union an annotated slot onto its cyclic alias's nominal key; tie
    /// a slot typed as a class to the class's field widths (no-op for
    /// every other annotation). `Item[]` wraps the slot key in `Elem`
    /// per array layer — the *elements* are the instances.
    pub(super) fn alias_ann_union(&mut self, key: SlotKeyId, ann: &str) {
        self.alias_ann_union_in(key, ann, &mut Vec::new());
    }

    /// [`Self::alias_ann_union`] inside the registration of the
    /// instantiation keys `open` (outermost first).
    fn alias_ann_union_in(&mut self, key: SlotKeyId, ann: &str, open: &mut Vec<String>) {
        let Some((base, depth)) = named_ref(ann) else {
            return;
        };
        let mut k = key;
        for _ in 0..depth {
            k = self.keys.elem(k);
        }
        if !self.nominal_aliases.contains(base) {
            if self
                .classes
                .binary_search_by(|c| c.as_str().cmp(base))
                .is_ok()
            {
                self.class_field_widths(k, base);
                return;
            }
            // Generic instantiation key — register lazily on first
            // sighting; built-ins / unknown heads fall through to the
            // D3 per-slot path.
            if !(base.contains('<') && self.register_inst_key(&base.to_string(), open)) {
                return;
            }
        }
        let ck = self.keys.class(base);
        self.mark_containerish(ck);
        self.mark_containerish(k);
        self.uf.union(&self.keys, ck, k);
    }

    /// Every instance of class `class` has the class's one layout, so a
    /// number field read through the slot `k` typed as the class answers
    /// with the layout's width, whichever road the instance took into
    /// the slot (an element of an array held in another class's field
    /// reaches no `__new_C` result by the value flow alone). An edge from
    /// the layout to the slot, not a union: the slot stays its own
    /// container class and widens no layout. The lowerer's own classes
    /// (`__`-named: generator frames and the like) join their slots by
    /// their own nominal fields and are left alone.
    fn class_field_widths(&mut self, k: SlotKeyId, class: &str) {
        if class.starts_with("__") {
            return;
        }
        let ck = self.keys.class(class);
        for (fname, fann) in self.object_fields(class) {
            if !super::json_seed::number_domain(Some(&fann)) {
                continue;
            }
            let (a, b) = (self.keys.field(k, &fname), self.keys.field(ck, &fname));
            self.mark_containerish(a);
            self.c_edges.entry(b).or_default().push((a, false));
        }
    }

    /// First sighting of a generic instantiation key (`Rec<number>`):
    /// admit it to the nominal set and union its substituted field
    /// annotations onto the key's Class projections. Lowering reserves
    /// one memo'd layout per key shared by every consuming slot, so
    /// widths must join at type granularity — per-slot widths would be
    /// lowering-order sensitive. Recursive fields re-enter
    /// `alias_ann_union`, which registers indirect keys (`Rec<number>`
    /// surfacing only inside `Wrap<number>`'s substituted fields) the
    /// same way; the nominal-set insert above the recursion makes the
    /// closure terminate. Returns false for non-generic heads and bare
    /// `__alias__` decls (those resolve to their underlying type — no
    /// struct layout, nothing to join).
    ///
    /// A field may instantiate a generic in flight with a larger
    /// argument (`class L<T> { next: L<T[]> }`), whose layers never
    /// repeat a key: a key longer than one of the same head in `open`
    /// is that growth, and is left to register when an annotation names
    /// it on its own.
    fn register_inst_key(&mut self, key: &String, open: &mut Vec<String>) -> bool {
        let Some(open_at) = key.find('<') else {
            return false;
        };
        let Some((tp_names, fields, _)) = self.generic_decls.get(&key[..open_at]).cloned() else {
            return false;
        };
        if alias_target(&fields).is_some() {
            return false;
        }
        if self.nominal_aliases.contains(key) {
            return true;
        }
        let head = &key[..=open_at];
        if open
            .iter()
            .any(|k| k.len() < key.len() && k.starts_with(head))
        {
            return false;
        }
        self.nominal_aliases.insert(key.clone());
        let args = super::escape::split_inst_args(&key[open_at + 1..key.len() - 1]);
        if args.len() != tp_names.len() {
            return true; // malformed spelling; lowering rejects loudly
        }
        let subst: Vec<(String, String)> = tp_names
            .into_iter()
            .zip(args.iter().map(|a| a.to_string()))
            .collect();
        open.push(key.clone());
        for (fname, fann) in &fields {
            let substituted = crate::ast::type_ann::subst::substitute_in_ann(fann, &subst);
            let fk = self.keys.field(self.keys.class(key), fname);
            self.alias_ann_union_in(fk, &substituted, open);
        }
        open.pop();
        true
    }

    /// Annotation-driven nominal hookups, the alias analog of
    /// `nominal_unions`: fn signatures and named-type fields naming a
    /// cyclic alias glue onto its Class key. The field rule is the
    /// recursion-depth collapse point.
    pub(super) fn alias_nominal_unions(&mut self) {
        let ast = self.ast;
        for stmt in &ast.stmts {
            match stmt {
                Stmt::FnDecl {
                    name,
                    params,
                    return_type,
                    ..
                } => {
                    for p in params {
                        if let Some(ann) = &p.type_ann {
                            let k = self.keys.param(name, &p.name);
                            self.alias_ann_union(k, ann);
                        }
                    }
                    if let Some(ann) = return_type {
                        self.alias_ann_union(self.keys.ret(name), ann);
                    }
                }
                Stmt::TypeDecl {
                    name,
                    type_params,
                    fields,
                } => {
                    if !type_params.is_empty() {
                        continue;
                    }
                    for (fname, ann) in fields {
                        let fk = self.keys.field(self.keys.class(name), fname);
                        self.alias_ann_union(fk, ann);
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lexer, parser};

    fn cyclic(src: &str) -> HashSet<String> {
        let tokens = lexer::tokenize(src).expect("lex");
        let ast = parser::parse(src, &tokens).expect("parse");
        cyclic_alias_names(&ast)
    }

    #[test]
    fn self_referential_alias_is_cyclic() {
        let c = cyclic("type Item = { v: number; next: Item | null };");
        assert!(c.contains("Item"));
    }

    #[test]
    fn step_alias_is_nominal_but_not_cyclic() {
        let src = "type __step_g = { value: number; done: boolean };";
        let tokens = lexer::tokenize(src).expect("lex");
        let ast = parser::parse(src, &tokens).expect("parse");
        assert!(nominal_alias_names(&ast).contains("__step_g"));
        assert!(cyclic_alias_names(&ast).is_empty());
    }

    #[test]
    fn acyclic_alias_is_not() {
        let c = cyclic("type P = { x: number };\ntype Q = { p: P | null };");
        assert!(c.is_empty());
    }

    #[test]
    fn mutual_recursion_marks_both() {
        let c =
            cyclic("type A = { x: number; b: B | null };\ntype B = { y: number; a: A | null };");
        assert!(c.contains("A") && c.contains("B"));
    }

    #[test]
    fn array_face_cycle_detected() {
        let c = cyclic("type Tree = { w: number; kids: Tree[] };");
        assert!(c.contains("Tree"));
    }

    #[test]
    fn named_ref_spellings() {
        assert_eq!(named_ref("Item"), Some(("Item", 0)));
        assert_eq!(named_ref("Item | null"), Some(("Item", 0)));
        assert_eq!(named_ref("null | Item"), Some(("Item", 0)));
        assert_eq!(named_ref("Item[]"), Some(("Item", 1)));
        assert_eq!(named_ref("Item[][]"), Some(("Item", 2)));
        // parser normal form for `T | null`
        assert_eq!(named_ref("__null(Item)"), Some(("Item", 0)));
        assert_eq!(named_ref("__undef(Item[])"), Some(("Item", 1)));
        assert_eq!(named_ref("__nullish(Item)[]"), Some(("Item", 1)));
        assert_eq!(named_ref("A | B"), None);
        assert_eq!(named_ref("{ x: Item }"), None);
        assert_eq!(named_ref("__fn(A)->(B)"), None);
        assert_eq!(named_ref("number"), Some(("number", 0)));
    }
}
