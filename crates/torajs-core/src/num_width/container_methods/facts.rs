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
    crate::ast::elem_call_miss::elem_call_may_miss(name) || name == "get"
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
    written_positions_in(&ast.exprs, name, args)
}

/// [`written_positions`] for a pass that holds only the expression
/// arena.
pub(crate) fn written_positions_in(exprs: &[Expr], name: &str, args: &[ExprId]) -> Range<usize> {
    let n = args.len();
    let spread = || (args.iter()).any(|a| matches!(exprs[a.0 as usize], Expr::Spread { .. }));
    match stores(name) {
        None => 0..0,
        Some(s) if s.spreads => 0..0,
        Some(_) if spread() => 0..n,
        Some(s) => s.positions(n),
    }
}

/// The positions among `args` whose value the receiver or the product
/// keeps, as it is or element by element: [`written_positions`], and
/// every argument of a [`Stores::spreads`] row. For a reader that asks
/// whether a value stays on the heap, not where it lands.
pub(crate) fn kept_positions(ast: &Ast, name: &str, args: &[ExprId]) -> Range<usize> {
    match stores(name) {
        Some(s) if s.spreads => 0..args.len(),
        _ => written_positions(ast, name, args),
    }
}

/// What a method that stores some of its arguments does with them.
/// The one list of such methods: every reader asks this table.
#[derive(Clone, Copy)]
pub(crate) struct Stores {
    from: usize,
    to: usize,
    /// The value lands in an array's element slots (§23.1.3), which
    /// hold it as it is: every row but a Map's `set` and a Set's `add`.
    /// A typed array's `set` converts each value to a number before it
    /// stores it (§23.2.3.26).
    pub(crate) array_elems: bool,
    /// The value lands in the receiver itself rather than in a product:
    /// `toSpliced` and `with` leave the receiver as it was (§23.1.3.35,
    /// §23.1.3.39).
    pub(crate) in_place: bool,
    /// An argument IsConcatSpreadable answers true for is stored
    /// element by element, any other as one element (§23.1.3.2 step
    /// 5.b / 5.c): no position is known to land as it is, so
    /// [`written_positions`] answers none and [`writes_array_elems`]
    /// false for such a row.
    pub(crate) spreads: bool,
}

impl Stores {
    /// The positions this row writes among `n` arguments, spreads
    /// aside.
    pub(crate) fn positions(self, n: usize) -> Range<usize> {
        n.min(self.from)..n.min(self.to)
    }
}

/// The row of the method `name`, or `None` for a method that stores
/// none of its arguments.
pub(crate) fn stores(name: &str) -> Option<Stores> {
    let (from, to, array_elems, in_place, spreads) = match name {
        "push" | "unshift" => (0, usize::MAX, true, true, false),
        "fill" => (0, 1, true, true, false),
        "splice" => (2, usize::MAX, true, true, false),
        "toSpliced" => (2, usize::MAX, true, false, false),
        "with" => (1, 2, true, false, false),
        "concat" => (0, usize::MAX, true, false, true),
        "set" => (1, 2, false, true, false),
        "add" => (0, 1, false, true, false),
        _ => return None,
    };
    Some(Stores {
        from,
        to,
        array_elems,
        in_place,
        spreads,
    })
}

/// True for the methods of [`written_args`] that store into an array's
/// element slots ([`Stores::array_elems`]), a value as it is.
pub(crate) fn writes_array_elems(name: &str) -> bool {
    stores(name).is_some_and(|s| s.array_elems && !s.spreads)
}

#[cfg(test)]
#[path = "facts_tests.rs"]
mod tests;
