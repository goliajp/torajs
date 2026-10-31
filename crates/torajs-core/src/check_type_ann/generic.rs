//! Generic-annotation resolution (`Head<args>` spellings), split out
//! of `resolve_type_ann_inner` (2026-07-03, fn-debt decomp). The two
//! pre-split guard blocks (builtin generics that fall through, then
//! generic-alias instantiation / Promise / erased containers ending
//! in a hard None) merge into one fn — the caller's single `<...>`
//! guard reaches this in the same order, so fall-through semantics
//! are unchanged. The two inline depth-aware `|` splitters collapse
//! into `markers::split_top_pipe`.

use crate::ast::PropKey;
use std::collections::{HashMap, HashSet};

use crate::check::{GenericAliasMap, Type};
use crate::check_type_ann_substitute::ann_substitute;

use super::markers::split_top_pipe;
use super::resolve_type_ann_inner;

pub(super) fn resolve_generic(
    name: &str,
    open_idx: usize,
    aliases: &HashMap<String, Type>,
    type_params: &[String],
    generic_aliases: &GenericAliasMap,
    in_flight: &mut HashSet<String>,
) -> Option<Type> {
    let head = &name[..open_idx];
    if matches!(head, "Array" | "ReadonlyArray" | "Iterable") {
        let inner = &name[open_idx + 1..name.len() - 1];
        // Single arg only — Array<T1, T2> is invalid TS.
        if split_top_pipe(inner).len() == 1 {
            return resolve_type_ann_inner(inner, aliases, type_params, generic_aliases, in_flight)
                .map(|t| Type::Array(Box::new(t)));
        }
    }
    // P5.1 — `IteratorResult<T>` is the spec-shaped step value
    // produced by an iterator's `next()` method (ES §27.1.2.1).
    // Structural alias for `{ value: T, done: boolean }`. The
    // existing generator desugar emits the same shape under a
    // per-generator `__step_<name>` alias; this lets user-class
    // iterators (P5.2) annotate `next(): IteratorResult<T>`
    // without minting their own per-iterator alias.
    if head == "IteratorResult" {
        let inner = &name[open_idx + 1..name.len() - 1];
        if split_top_pipe(inner).len() == 1
            && let Some(value_ty) =
                resolve_type_ann_inner(inner, aliases, type_params, generic_aliases, in_flight)
        {
            return Some(Type::struct_of(vec![
                ("value".into(), value_ty),
                ("done".into(), Type::Boolean),
            ]));
        }
    }
    // P5.1 — `Iterator<T>` / `IterableIterator<T>` are opaque
    // iterable objects whose only typed surface is `.next() →
    // IteratorResult<T>`. Resolved as Type::Any for now — the
    // for-of dispatch in P5.3 Phase B will inspect the runtime
    // class to find the `[Symbol.iterator]` / `next` methods.
    // User can still annotate fields as `Iterator<T>` without
    // surfacing a "unresolved type" error.
    if matches!(head, "Iterator" | "IterableIterator") {
        let inner = &name[open_idx + 1..name.len() - 1];
        if split_top_pipe(inner).len() == 1 {
            let _ = resolve_type_ann_inner(inner, aliases, type_params, generic_aliases, in_flight);
            return Some(Type::Any);
        }
    }
    if let Some((_, _, is_class, _)) = generic_aliases.get(head) {
        // Blade 3 (RFC 20260815-generic-nominal-identity) — a generic
        // CLASS instantiation is nominal: `Box<number>` answers
        // `ClassRef("Box<number>")` (the full key is its own canonical
        // ann), and structural consumers force one layer through
        // `resolve_class_ref` → `expand_instantiation_full` exactly
        // like the recursive-alias back-edge. A generic `type` alias
        // keeps the structural expansion — it has no nominal identity.
        if *is_class {
            return Some(Type::ClassRef(name.to_string()));
        }
        return expand_instantiation(
            name,
            open_idx,
            aliases,
            type_params,
            generic_aliases,
            in_flight,
        );
    }
    // T-15 (v0.5.0) — `Promise<T>` is a built-in generic type
    // when the user hasn't shadowed it with a `class Promise<T>`
    // (which would have populated generic_aliases above). The
    // resolver checks user decls FIRST so existing user-class
    // patterns (e.g. test262-port/promise-001-basic.ts) keep
    // working through the v0.5 transition. T-15.h reserves
    // `Promise` as a built-in name and forces migration.
    if head == "Promise" {
        let inner = &name[head.len() + 1..name.len() - 1];
        let inner_ty =
            resolve_type_ann_inner(inner, aliases, type_params, generic_aliases, in_flight)?;
        return Some(Type::Promise(Box::new(inner_ty)));
    }
    // `Map<K, V>` / `Set<T>` / `WeakMap<K, V>` / `WeakSet<T>` —
    // builtin container generics whose K / V are erased at the
    // type-system layer (Type::Map / Type::Set / Type::WeakMap /
    // Type::WeakSet have no Box payload — typed `.get` / `.set`
    // arg/return wiring is handled elsewhere via the method-table
    // arm in check.rs). Validate each type-arg is resolvable so
    // typos still surface, then return the erased container type.
    // Mirrors the bare `Map` / `Set` arm below; this arm covers the
    // parametric spelling users actually write (`Map<number, string>`
    // becomes the flat ann string `Map<number|string>` from
    // `parse_type_ann`).
    if matches!(
        head,
        "Map"
            | "Set"
            | "WeakMap"
            | "WeakSet"
            | "WeakRef"
            | "FinalizationRegistry"
            | "ReadonlyMap"
            | "ReadonlySet"
            | "MapIter"
            | "mapiter"
            | "ArrIter"
            | "arriter"
    ) {
        let inner = &name[open_idx + 1..name.len() - 1];
        // Depth-aware split of inner at `|` (same shape as the
        // generic-instantiation decoder above) so nested generics
        // like `Map<string, Array<number>>` (flat `Map<string|Array<number>>`)
        // resolve their args correctly.
        let args = split_top_pipe(inner);
        let mut resolved = Vec::with_capacity(args.len());
        for arg in &args {
            resolved.push(resolve_type_ann_inner(
                arg,
                aliases,
                type_params,
                generic_aliases,
                in_flight,
            )?);
        }
        let arg = |i: usize| Box::new(resolved.get(i).cloned().unwrap_or(Type::Any));
        return Some(match head {
            "Map" | "ReadonlyMap" => Type::Map(arg(0), arg(1)),
            "Set" | "ReadonlySet" => Type::Set,
            "WeakMap" => Type::WeakMap,
            "WeakSet" => Type::WeakSet,
            // Chunk 629 — `WeakRef<T>` erases like its weak-family
            // siblings (deref() answers Any; the target
            // type is validated above, then dropped).
            "WeakRef" => Type::WeakRef,
            // Held-value type validated above; the cell is any-lane.
            "FinalizationRegistry" => Type::Any,
            "MapIter" | "mapiter" => Type::MapIter(arg(0)),
            "ArrIter" | "arriter" => Type::ArrIter,
            _ => unreachable!(),
        });
    }
    None
}

/// The user generic-alias / generic-class instantiation body — the
/// `generic_aliases` hit of [`resolve_generic`], verbatim. Split out
/// (rotation 413 blade 3a) so `resolve_class_ref` can FORCE one layer
/// of structural expansion for a `ClassRef("Box<number>")` key without
/// going through `resolve_generic` — the nominal short-circuit blade 3
/// adds there would otherwise answer the same ClassRef back and the
/// unwrap could never make progress.
fn expand_instantiation(
    name: &str,
    open_idx: usize,
    aliases: &HashMap<String, Type>,
    type_params: &[String],
    generic_aliases: &GenericAliasMap,
    in_flight: &mut HashSet<String>,
) -> Option<Type> {
    let head = &name[..open_idx];
    let (tp_names, fields, _, optional) = generic_aliases.get(head)?;
    let inner = &name[open_idx + 1..name.len() - 1];
    // Split inner at depth-0 `|`.
    let args = split_top_pipe(inner);
    if args.len() != tp_names.len() {
        return None;
    }
    // Substitute each tp_name with its arg ann in every field's
    // annotation string, then recursively resolve.
    let subst: Vec<(String, String)> = tp_names
        .iter()
        .cloned()
        .zip(args.iter().map(|s| s.to_string()))
        .collect();
    // V3-18 wedge — generic bare alias (`type Pair<T> = T[]`)
    // uses the same single-field "__alias__" sentinel; resolve
    // directly to the substituted underlying type instead of
    // wrapping in a Struct.
    if fields.len() == 1 && fields[0].0 == "__alias__" {
        let substituted = ann_substitute(&fields[0].1, &subst);
        return resolve_type_ann_inner(
            &substituted,
            aliases,
            type_params,
            generic_aliases,
            in_flight,
        );
    }
    // Recursive instantiation (`type Rec<T> = { next: Rec<T> |
    // null }`): a field of `Rec<number>` mentions `Rec<number>`
    // again. Without a guard this recurses forever — Struct is
    // a structural tree and a recursive type has no finite
    // expansion. Mirror of the non-generic V3-05 solution: the
    // back-edge becomes a nominal ClassRef whose name is the
    // full instantiation key (its own canonical ann), resolved
    // lazily one layer per access by resolve_class_ref.
    // A field may also instantiate its own type with a larger argument
    // (`class L<T> { next: L<T[]> }`), whose layers never repeat a key:
    // a key longer than one of the same head already in flight is that
    // growth, and takes the same lazy back-edge.
    if in_flight.contains(name) || grows_in_flight(name, open_idx, in_flight) {
        return Some(Type::ClassRef(name.to_string()));
    }
    in_flight.insert(name.to_string());
    let mut field_tys: Vec<(PropKey, Type)> = Vec::new();
    for (fname, fann) in fields {
        let substituted = ann_substitute(fann, &subst);
        let Some(ty) = resolve_type_ann_inner(
            &substituted,
            aliases,
            type_params,
            generic_aliases,
            in_flight,
        ) else {
            in_flight.remove(name);
            return None;
        };
        field_tys.push((fname.clone(), ty));
    }
    in_flight.remove(name);
    let fields = crate::check::StructFields::from(field_tys);
    Some(Type::Struct(fields.with_optional(optional.iter().cloned())))
}

/// Does `name` (head before `open_idx`) grow past an in-flight key of
/// the same head? Keys of bounded size repeat, so a layer chain that
/// never repeats one grows past some key still in flight.
fn grows_in_flight(name: &str, open_idx: usize, in_flight: &HashSet<String>) -> bool {
    in_flight.iter().any(|k| grows_from(name, open_idx, k))
}

/// Is `name` (head before `open_idx`) an instantiation of `prior`'s
/// class whose type arguments strictly contain one of `prior`'s
/// (`L<number[]>` from `L<number>`)? A field instantiating its own
/// class with an unrelated, merely longer argument (`P<string>` inside
/// `P<number>`) is a key of its own, not growth.
pub(crate) fn grows_from(name: &str, open_idx: usize, prior: &str) -> bool {
    let head = &name[..=open_idx];
    if prior == name || !prior.starts_with(head) || !prior.ends_with('>') {
        return false;
    }
    let olds = split_top_pipe(&prior[open_idx + 1..prior.len() - 1]);
    let news = split_top_pipe(&name[open_idx + 1..name.len() - 1]);
    news.iter()
        .map(|a| a.trim())
        .any(|a| (olds.iter().map(|o| o.trim())).any(|o| a.len() > o.len() && contains_term(a, o)))
}

/// Does `term` occur in `ann` as a whole type, not inside a longer
/// name (`number` in `number[]`, not `T` in `Tree`)?
fn contains_term(ann: &str, term: &str) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    ann.match_indices(term).any(|(i, _)| {
        let before = ann[..i].chars().next_back();
        let after = ann[i + term.len()..].chars().next();
        !before.is_some_and(ident) && !after.is_some_and(ident)
    })
}

/// Force-expand entry for a generic-instantiation ClassRef key
/// (`"Box<number>"`) — one structural layer, bypassing the nominal
/// short-circuit `resolve_generic` applies to generic classes. Falls
/// back to the ordinary resolver for any other key shape, which keeps
/// it exactly equivalent to the `resolve_type_ann_full` call it
/// replaced at the `resolve_class_ref` unwrap site. `type_params`
/// names the tp environment for keys spelled inside a generic body
/// (`"Box<T>"` — the args must resolve as TypeVars there); an
/// instantiated key passes `&[]`.
pub(crate) fn expand_instantiation_full(
    name: &str,
    aliases: &HashMap<String, Type>,
    type_params: &[String],
    generic_aliases: &GenericAliasMap,
) -> Option<Type> {
    if let Some(open_idx) = name.find('<')
        && name.ends_with('>')
        && generic_aliases.contains_key(&name[..open_idx])
    {
        let mut in_flight = HashSet::new();
        return expand_instantiation(
            name,
            open_idx,
            aliases,
            type_params,
            generic_aliases,
            &mut in_flight,
        );
    }
    super::resolve_type_ann_full(name, aliases, type_params, generic_aliases)
}
