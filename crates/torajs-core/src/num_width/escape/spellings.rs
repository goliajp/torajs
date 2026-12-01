//! Readers of the annotation spellings the escape seeding asks about:
//! unions, nullish numbers, generic argument lists and `Map` values.

use crate::ast::type_ann::{array, kw, marker};

/// The annotation spellings `parse_type` folds to Any.
/// A `number | undefined` slot (`x?: number`, `o: { a?: number }`,
/// `let x: number;`): it materializes as a boxed `any`, and what it
/// hands an arithmetic or a slot downstream is §7.1.4
/// ToNumber(undefined), which is NaN. The slot's own repr is fixed by
/// the annotation, but every slot its value flows into must be able
/// to spell NaN — an I64 one truncated `x * 2` on an absent `x` to 0.
/// Seeding the slot F64 sends that through the fixpoint.
pub(super) fn holds_undefined_number(ann: &str) -> bool {
    crate::ast::type_ann::nullish::nullish_inner(ann)
        .is_some_and(|inner| inner.trim() == kw::NUMBER)
}

/// The members of a union face `__union(A|B)`, under an optional
/// nullish marker.
pub(super) fn union_members(ann: &str) -> Option<Vec<&str>> {
    let inner = union_inner(crate::ast::type_ann::nullish::strip_nullish(ann.trim()))?;
    Some(crate::ast::type_ann::scan::split_top_pipe(inner))
}

/// How many `[]` an array of a union element (`__union(A|B)[]`,
/// `__null(__union(A|B)[])[]`) is deep, or None for any other face.
pub(super) fn union_elem_depth(ann: &str) -> Option<usize> {
    let mut t = ann.trim();
    let mut depth = 0;
    loop {
        if let Some(inner) = crate::ast::type_ann::nullish::nullish_inner(t) {
            t = inner.trim();
        } else if let Some(inner) = array::suffix_array_elem(t) {
            t = inner.trim_end();
            depth += 1;
        } else {
            break;
        }
    }
    (depth > 0 && union_inner(t).is_some()).then_some(depth)
}

/// The text inside `__union( .. )` when that marker's parenthesis is
/// the one closing `t`.
pub(super) fn union_inner(t: &str) -> Option<&str> {
    let inner = marker::union_body(t)?;
    let mut d: i32 = 0;
    for b in inner.bytes() {
        match b {
            b'(' => d += 1,
            b')' => {
                d -= 1;
                if d < 0 {
                    return None;
                }
            }
            _ => {}
        }
    }
    (d == 0).then_some(inner)
}

pub(super) fn is_any_face(base: &str) -> bool {
    matches!(base, kw::ANY | kw::UNKNOWN | "object")
}

/// A generic instantiation's argument list (`number|Pair<a|b>`), split
/// at depth-0 `|` — the instantiation key spells its argument
/// separator that way.
pub(in crate::num_width) fn split_inst_args(inner: &str) -> Vec<&str> {
    let mut args: Vec<&str> = Vec::new();
    let mut d: i32 = 0;
    let mut last = 0usize;
    for (i, &b) in inner.as_bytes().iter().enumerate() {
        match b {
            b'<' | b'(' => d += 1,
            b'>' | b')' => d -= 1,
            b'|' if d == 0 => {
                args.push(&inner[last..i]);
                last = i + 1;
            }
            _ => {}
        }
    }
    if !inner.is_empty() {
        args.push(&inner[last..]);
    }
    args
}

/// A `Map` annotation whose value face is not `number` (`Map<K, any>`,
/// a union, a type parameter): a `Map<K, number>` handed to it may be
/// written any value there, so the typed value lane
/// (`ssa_lower_map_num_lane`) must not claim the Map.
pub(super) fn map_value_escapes(ann: &str) -> bool {
    let t = crate::ast::type_ann::nullish::strip_nullish(ann.trim());
    let Some(args) = array::generic_args(t, "Map") else {
        return false;
    };
    match crate::ast::type_ann::scan::split_top_pipe(args).as_slice() {
        [_, v] => v.trim() != kw::NUMBER,
        _ => true,
    }
}
