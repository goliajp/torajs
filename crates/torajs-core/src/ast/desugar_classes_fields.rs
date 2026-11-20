//! `desugar_classes` field-inheritance flattening (chunk 179, 2026-06-28).
//!
//! Extracted from `ast/desugar_classes.rs` (Pass 1 sub-section after
//! parent_map build, before method_owners walk). Pure read of
//! `class_index`; returns the flattened `full_fields` HashMap consumed
//! later in default-init synthesis + Pass 3 TypeDecl emission +
//! factory body assembly. Panics on inheritance-graph violations
//! (forward-reference parent / subclass field collision).
//!
//! M5.2 rules enforced here:
//!   * parent must be declared before subclass (forward refs rejected
//!     so field flattening is trivially order-correct). Rotation 373
//!     (L3b 373-05) narrows this to STATEMENT-position classes: an
//!     expression-position class inside an enclosing class body
//!     (`ast.class_expr_deferred`) evaluates when that body RUNS —
//!     after every top-level definition completed — so its parent may
//!     sit anywhere in the index; the flattening fixpoint below is
//!     its order authority (a truly missing parent still panics).
//!   * a subclass may redeclare a parent field whose slot its type fits
//!     (it keeps the parent's slot, `desugar_classes_field_redecl`); a
//!     wider or unknown type is still refused.
//!
//! A violation of either goes to `ast.class_errors`. The flattening is
//! pure data computation; the one write, the plain optional marks of
//! inherited fields, follows it.

use super::desugar_classes_field_redecl::{Redecl, declared_views};
use super::desugar_classes_super::ClassIndexEntry;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, PropKey};
use std::collections::{HashMap, HashSet};

/// Whether every class's parent is a class the static lane can lay
/// out first: a statement-position class's parent is declared before
/// it in `class_index`; an expression-position class
/// (`ast.class_expr_deferred`) evaluates when its enclosing body runs,
/// so its parent may sit anywhere in the index, but the chain from it
/// must end. Every pass that walks a parent chain after this one relies
/// on it, and most of them do not guard against a cycle, so it runs
/// before all of them. A violation goes to `ast.class_errors`.
pub(super) fn heritage_order_holds(ast: &mut Ast, class_index: &[ClassIndexEntry]) -> bool {
    let parent_of: HashMap<&str, Option<&str>> = class_index
        .iter()
        .map(|e| (e.1.as_str(), e.3.as_deref()))
        .collect();
    let mut declared_so_far: HashSet<&str> = HashSet::new();
    let mut refused: Option<(&str, &str)> = None;
    for (_, cname, _tp, parent, _, _, _, _, _, _) in class_index {
        if let Some(p) = parent.as_deref() {
            let ok = match ast.class_expr_deferred.contains(cname) {
                false => declared_so_far.contains(p),
                true => chain_ends(&parent_of, cname),
            };
            if !ok {
                refused = Some((cname.as_str(), p));
                break;
            }
        }
        declared_so_far.insert(cname.as_str());
    }
    let Some((cname, p)) = refused else {
        return true;
    };
    let msg = format!(
        "not yet supported: `{cname} extends {p}` — parent class `{p}` must be declared \
         before `{cname}` in the same scope (and must exist as a class, not a type alias)"
    );
    ast.class_errors.push(msg);
    false
}

/// Whether the parent chain from `start` reaches a class without a
/// parent within as many steps as there are classes.
fn chain_ends(parent_of: &HashMap<&str, Option<&str>>, start: &str) -> bool {
    let mut cur = start;
    for _ in 0..=parent_of.len() {
        match parent_of.get(cur) {
            Some(Some(p)) => cur = *p,
            Some(None) => return true,
            None => return false,
        }
    }
    false
}

/// [`compute_full_fields`], with the plain optional mark of every
/// inherited field made the parent's ([`inherit_plain_optional`]).
/// Assumes [`heritage_order_holds`]; a refused field declaration goes to
/// `ast.class_errors`.
pub(super) fn full_fields(
    ast: &mut Ast,
    class_index: &[ClassIndexEntry],
) -> HashMap<String, Vec<(PropKey, String)>> {
    let mut errors = Vec::new();
    let full_fields = compute_full_fields(ast, class_index, &mut errors);
    ast.class_errors.extend(errors);
    inherit_plain_optional(ast, &full_fields);
    full_fields
}

fn compute_full_fields(
    ast: &Ast,
    class_index: &[ClassIndexEntry],
    errors: &mut Vec<String>,
) -> HashMap<String, Vec<(PropKey, String)>> {
    // Compute the flattened (full) field list for each class along the
    // inheritance chain: parent's fields followed by self's. This is the
    // layout that `type C = { ... }` will declare and the factory will
    // default-initialize. A worklist fixpoint: an entry resolves once
    // its parent's flattened list exists — source order is one valid
    // schedule, so statement-position classes resolve in the first
    // sweep exactly as the old single pass did, and a deferred entry
    // whose parent comes later resolves in a subsequent sweep. No
    // progress with entries left = an unresolvable (or cyclic) parent.
    let mut full_fields: HashMap<String, Vec<(PropKey, String)>> = HashMap::new();
    // Generic-parent substitution needs the parent's type-param list.
    let tp_by_class: HashMap<&str, &Vec<String>> = class_index
        .iter()
        .map(|(_, cname, tp, _, _, _, _, _, _, _)| (cname.as_str(), tp))
        .collect();
    let mut pending: Vec<&ClassIndexEntry> = class_index.iter().collect();
    while !pending.is_empty() {
        let before = pending.len();
        let mut next: Vec<&ClassIndexEntry> = Vec::new();
        for entry in pending {
            let (_, cname, _tp, parent, fields, _, _, _, _, _) = entry;
            if let Some(p) = parent
                && !full_fields.contains_key(p)
            {
                next.push(entry);
                continue;
            }
            let mut combined: Vec<(PropKey, String)> = Vec::new();
            if let Some(p) = parent {
                // Present by the resolution gate just above.
                let pfields = full_fields.get(p).unwrap_or_else(|| {
                    panic!("internal: parent `{p}` of `{cname}` had no flattened fields")
                });
                // A generic parent's field types spell ITS type params
                // (`class Box<T> { v: T }`), which resolve nowhere in
                // the subclass — substitute the heritage arguments in
                // (`extends Box<number>` → `v: number`). A generic
                // parent extended with no written arguments gets
                // `any` per slot, the transpiled-JS behavior. Chains
                // compose: the parent's own flattened list already
                // carries ITS substitution, so each hop only ever
                // sees one class's params.
                match tp_by_class.get(p.as_str()) {
                    Some(ptp) if !ptp.is_empty() => {
                        let written = ast.class_parent_type_args.get(cname);
                        let subst: Vec<(String, String)> = ptp
                            .iter()
                            .enumerate()
                            .map(|(i, tp)| {
                                let arg = written
                                    .and_then(|a| a.get(i))
                                    .cloned()
                                    .unwrap_or_else(kw::any);
                                (tp.clone(), arg)
                            })
                            .collect();
                        combined.extend(pfields.iter().map(|(n, t)| {
                            (
                                n.clone(),
                                crate::ast::type_ann::subst::ann_substitute(t, &subst),
                            )
                        }));
                    }
                    _ => combined.extend(pfields.iter().cloned()),
                }
            }
            // Everything in `combined` up to here came from the parent, so
            // this index separates "collides with an inherited field" from
            // "declared twice in this class" below.
            let inherited = combined.len();
            for (fn_, ft) in fields {
                if let Some(at) = combined.iter().position(|(n, _)| n == fn_) {
                    // a redeclared inherited field keeps the parent's slot
                    // (`desugar_classes_field_redecl`)
                    if at < inherited {
                        let pt = &combined[at].1;
                        let is_class = |m: &str| tp_by_class.contains_key(m);
                        let msg = match super::desugar_classes_field_redecl::redeclared(pt, ft) {
                            Redecl::KeepsSlot => continue,
                            Redecl::NotAssignable => not_assignable(cname, fn_, ft, pt),
                            Redecl::Unsupported if certainly_not_assignable(pt, ft, is_class) => {
                                not_assignable(cname, fn_, ft, pt)
                            }
                            Redecl::Unsupported => format!(
                                "not yet supported: subclass `{cname}` redeclares parent field \
                                 `{}: {pt}` as `{ft}`",
                                fn_.lossy()
                            ),
                        };
                        errors.push(msg);
                        continue;
                    }
                    // Not an inheritance problem at all: the class declares
                    // `fn_` twice (TS2300), so the message names no parent.
                    errors.push(format!(
                        "type error: duplicate identifier `{}` in class `{cname}` (TS2300)",
                        fn_.lossy()
                    ));
                    continue;
                }
                combined.push((fn_.clone(), ft.clone()));
            }
            full_fields.insert(cname.clone(), declared_views(ast, entry, combined));
        }
        if next.len() == before {
            let (_, cname, _tp, parent, _, _, _, _, _, _) = next[0];
            let p = parent.as_deref().unwrap_or("<none>");
            panic!(
                "internal: `{cname} extends {p}` has no flattened parent although the \
                 heritage order was checked"
            );
        }
        pending = next;
    }
    full_fields
}

fn not_assignable(cname: &str, field: &PropKey, own: &str, parent: &str) -> String {
    format!(
        "type error: property `{}` of type `{own}` in `{cname}` is not assignable to the \
         same property of type `{parent}` in its base class (TS2416)",
        field.lossy()
    )
}

/// Whether a redeclaration the slot cannot hold is one TS refuses for
/// certain (TS2416): each member of the parent's union is a primitive or
/// a class, and every member of `own` outside it is `unknown` or a
/// primitive. A wider type TS accepts (`any`, an object type) is not.
fn certainly_not_assignable(parent: &str, own: &str, is_class: impl Fn(&str) -> bool) -> bool {
    use super::desugar_classes_field_redecl::{PRIMITIVES, members};
    let (pm, om) = (members(parent), members(own));
    let mut extra = om.iter().filter(|m| !pm.contains(*m)).peekable();
    extra.peek().is_some()
        && pm.iter().all(|m| PRIMITIVES.contains(m) || is_class(m))
        && extra.all(|m| *m == kw::UNKNOWN || PRIMITIVES.contains(m))
}

/// Give each field a class inherits the plain optional mark its parent
/// gives it (`x?: number`), whatever the class itself writes. The slot
/// is one slot whichever class's view reads or writes it, and the mark
/// is what keeps an optional `number` slot an f64 holding the
/// undefined sentinel rather than a boxed value, so a redeclaration
/// (`x?: number` over `x?: number | undefined`) must not mark it
/// differently either.
fn inherit_plain_optional(ast: &mut Ast, full_fields: &HashMap<String, Vec<(PropKey, String)>>) {
    if ast.optional_members.plain.is_empty() {
        return;
    }
    let mut changed = true;
    while changed {
        changed = false;
        for (class, parent) in &ast.class_parents {
            let Some(p) = parent.as_deref() else { continue };
            for (k, _) in full_fields.get(p).into_iter().flatten() {
                let plain = &mut ast.optional_members.plain;
                let at = (class.clone(), k.clone());
                changed |= match plain.contains(&(p.to_string(), k.clone())) {
                    true => plain.insert(at),
                    false => plain.remove(&at),
                };
            }
        }
    }
}
