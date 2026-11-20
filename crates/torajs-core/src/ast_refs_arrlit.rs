//! Cluster-`values` follow-up (rotation 253) — the canonical `T[]`
//! spelling for an all-literal-element Array init on an un-annotated
//! top-level binding (`var values = [2, 1, 3];`, the dominant test262
//! prelude shape — read from fn bodies and parameter-default guards).
//!
//! Both the checker's pass_2 registration and the lowerer's K.3b slot
//! inference resolve the SAME string through their existing annotation
//! pipelines (the `__inlobj(...)` precedent in `ast_refs`), so the two
//! slots cannot drift — and the interned Arr layout unifies with an
//! equivalent written annotation.

use crate::ast::type_ann::{array, kw};
use crate::ast::{Ast, Expr, ExprId};

/// `None` — keeping the binding main-local — for any non-literal
/// element or mixed element shapes. Integral and fractional Number
/// literals unify to the wide `f64[]` slot at any shared nesting
/// depth (storing f64 bits in an i64 slot reads back garbage; the
/// reverse widens losslessly). Nested Array literals recurse
/// (`[[1, 2], [3]]` → `number[][]` — the test262 matrix prelude
/// shape).
///
/// A TOP-LEVEL empty literal (`var results = [];` — the test262
/// collector idiom) has no statically certain element type, so it
/// answers the wide `any[]` slot: every push boxes, reads are
/// kind-aware, and the K.6 empty-array fast path (`arr_alloc_any`)
/// mints the init. A NESTED empty literal still poisons its parent
/// to `None` — `[[]]` as `any[][]` would claim elem certainty the
/// outer spelling doesn't have.
pub(crate) fn arrlit_literal_elem_ann(ast: &Ast, init: ExprId) -> Option<String> {
    let Expr::Array(elems) = ast.get_expr(init) else {
        return None;
    };
    if elems.is_empty() {
        return Some(kw::any_array());
    }
    if let Some(ann) = arrlit_elem_ann_nonempty(ast, init) {
        return Some(ann);
    }
    // Typed synthesis failed (mixed shapes / null / undefined /
    // object-literal elems — `var a = [1, "two", null]`, the test262
    // mixed-fixture idiom). Any-slot-safe elements promote under the
    // wide `any[]` slot: the init lane boxes each elem
    // (`lower_array_any_literal`), reads are kind-aware. Since
    // rotation 546 that verdict admits runtime expressions too (call
    // results, shaped operators) — the tb2 any-index-call hazard the
    // old data-literal-only gate guarded is closed; see the shared
    // fn's doc.
    // An elision (`[1, 2, , 4]`) takes the Arr<Any> lane in every
    // lowering (§13.2.4 — the hole marking only exists there;
    // `ssa_lower_array`), so the slot spelling is the same wide
    // `any[]`; without this the binding stayed main-local and a named
    // fn's `arr[2] = 3` died at "index assign on non-array Ptr"
    // (test262 Array.prototype.every/…/15.4.4.16-7-1, eight cases).
    if elems.iter().all(|e| {
        matches!(ast.get_expr(*e), Expr::Elision)
            || crate::ast_refs_any_promote::any_slot_safe_value(ast, *e)
    }) {
        return Some(kw::any_array());
    }
    None
}

/// The recursive body — nested levels come back here directly, so a
/// nested empty literal answers `None` (poisons the parent) instead
/// of the top-level `any[]` arm.
fn arrlit_elem_ann_nonempty(ast: &Ast, init: ExprId) -> Option<String> {
    let Expr::Array(elems) = ast.get_expr(init) else {
        return None;
    };
    if elems.is_empty() {
        return None;
    }
    let mut elem_ann: Option<String> = None;
    for e in elems {
        let ann: String = match ast.get_expr(*e) {
            Expr::Number(n) => if n.fract() != 0.0 || n.abs() >= 9.223372036854776e18 {
                "f64"
            } else {
                kw::NUMBER
            }
            .to_string(),
            Expr::String(_) => kw::string(),
            Expr::Bool(_) => kw::boolean(),
            Expr::Array(_) => arrlit_elem_ann_nonempty(ast, *e)?,
            _ => return None,
        };
        elem_ann = Some(match elem_ann {
            None => ann,
            Some(prev) if prev == ann => prev,
            Some(prev) => unify_number_width(&prev, &ann)?,
        });
    }
    Some(array::suffix_array(elem_ann?))
}

/// `number`/`f64` unify to the wide spelling when their nesting
/// depths agree (`number[]` + `f64[]` → `f64[]`); anything else is a
/// genuine shape mix and answers `None`.
fn unify_number_width(a: &str, b: &str) -> Option<String> {
    let base_a = a.trim_end_matches("[]");
    let base_b = b.trim_end_matches("[]");
    let depth = (a.len() - base_a.len()) / 2;
    if a.len() - base_a.len() != b.len() - base_b.len() {
        return None;
    }
    if matches!((base_a, base_b), ("number", "f64") | ("f64", "number")) {
        return Some(format!("f64{}", "[]".repeat(depth)));
    }
    None
}
