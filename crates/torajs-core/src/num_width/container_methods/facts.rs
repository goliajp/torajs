//! What a method name or an annotation tells the member-call wiring.

use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId};
use std::ops::Range;

/// True for the methods that can answer `undefined` about an element,
/// which the F64 undefined-NaN sentinel is the only numeric repr of:
/// an I64-narrowed element slot cannot hold it, so being called is
/// itself a reason to widen the receiver's element class. Non-numeric
/// element classes never consume width seeds — no repr change there.
///
/// - `find` / `findLast` with no matching element answers `undefined`.
/// - `at` out of range (§23.1.3.1 step 6). It lowers through the same
///   checked index branch as `xs[i]`, it just isn't spelled that way,
///   so the index-read seed doesn't see it.
/// - `pop` / `shift` on an EMPTY array (§23.1.3.22 step 3.a,
///   §23.1.3.25 step 3.a) — a different exit from the out-of-range
///   one, and the last numeric shape that had nowhere to put the
///   answer: the all-integral form answered the slot's zero where the
///   same array holding one fraction already answered `undefined`.
/// - `get` on a `Map<K, number>` miss (§24.1.3.6 step 5) — the typed
///   value lane (`ssa_lower_map_num_lane`) reads the value as an f64.
pub(super) fn answers_undef_sentinel(name: &str) -> bool {
    matches!(name, "find" | "findLast" | "at" | "pop" | "shift" | "get")
}

/// True when an annotation names a number or a nesting of arrays of
/// them (`number`, `number[]`, `number[][]`), or is absent.
///
/// Only the elements of such a container ever carry a width, so joining
/// on the container is what carries the elements along.
pub(in crate::num_width) fn in_number_domain(ann: &Option<String>) -> bool {
    match ann.as_deref() {
        None => true,
        Some(t) => t.trim_end_matches("[]") == kw::NUMBER,
    }
}

/// The arguments the method `name` writes into its receiver's element
/// class: an array's `push` / `unshift` items, `fill`'s value, the
/// items of `splice` and `toSpliced` (whose product's class unions with
/// the receiver's, so feeding it covers both; unfed, an item of a
/// promoted receiver's product truncated to the class width), `with`'s
/// value, and a Map's `set` value or a Set's `add` value (read back by
/// `get`; on a non-container receiver the class has no consumer).
/// A spread among the arguments hides which position each value lands
/// in, so every argument counts then.
pub(in crate::num_width) fn written_args<'x>(
    ast: &Ast,
    name: &str,
    args: &'x [ExprId],
) -> &'x [ExprId] {
    &args[written_positions(ast, name, args)]
}

/// The positions of [`written_args`] among `args`, for a caller that
/// knows its arguments by position.
pub(crate) fn written_positions(ast: &Ast, name: &str, args: &[ExprId]) -> Range<usize> {
    let n = args.len();
    let spread = || (args.iter()).any(|a| matches!(ast.get_expr(*a), Expr::Spread { .. }));
    match name {
        "push" | "unshift" => 0..n,
        "fill" | "add" | "splice" | "toSpliced" | "with" | "set" if spread() => 0..n,
        "fill" | "add" => 0..n.min(1),
        "splice" | "toSpliced" => n.min(2)..n,
        "with" | "set" => n.min(1)..n.min(2),
        _ => 0..0,
    }
}

/// True for the methods of [`written_args`] that store into an array's
/// element slots (§23.1.3), which hold the value as it is: every row
/// but a Map's `set` and a Set's `add`. A typed array's `set` converts
/// each value to a number before it stores it (§23.2.3.26).
pub(crate) fn writes_array_elems(name: &str) -> bool {
    matches!(
        name,
        "push" | "unshift" | "fill" | "splice" | "toSpliced" | "with"
    )
}

#[cfg(test)]
#[path = "facts_tests.rs"]
mod tests;
