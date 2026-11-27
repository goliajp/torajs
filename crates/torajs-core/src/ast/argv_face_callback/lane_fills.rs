//! What an array iteration hands each parameter of its callback. The
//! width analysis (which parameter the elements and the receiver land
//! in) and the lowering (which arguments may meet a typed slot as
//! `any`) both read this one table.

/// One argument position of an iteration's callback call.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fill {
    /// the running accumulator (§23.1.3.24 «accumulator, kValue, k, O»)
    Acc,
    /// an element of the iterated array
    Elem,
    /// the element's index
    Index,
    /// the iterated array itself
    Array,
}

use Fill::*;

const ELEM_INDEX_ARRAY: &[Fill] = &[Elem, Index, Array];

/// The arguments the array method `method` calls its callback with, in
/// order; `None` for a name that is no callback-taking iteration.
pub(crate) fn iteration_fills(method: &str) -> Option<&'static [Fill]> {
    match method {
        "reduce" | "reduceRight" => Some(&[Acc, Elem, Index, Array]),
        // §23.1.3.30.2 SortCompare «x, y»
        "sort" | "toSorted" => Some(&[Elem, Elem]),
        // §23.1.2.1 step 5.e «kValue, k»
        "from" => Some(&[Elem, Index]),
        "map" | "filter" | "forEach" | "some" | "every" | "find" | "findIndex" | "findLast"
        | "findLastIndex" | "flatMap" => Some(ELEM_INDEX_ARRAY),
        _ => None,
    }
}

/// The arguments a lane of `method` calls its callback with, in order.
pub(crate) fn lane_fills(method: &str) -> &'static [Fill] {
    iteration_fills(method).unwrap_or(ELEM_INDEX_ARRAY)
}

/// The first parameter `method` hands an element to.
pub(crate) fn elem_position(method: &str) -> Option<usize> {
    lane_fills(method).iter().position(|f| *f == Elem)
}

/// The parameter a callback-taking iteration hands its receiver to
/// (`O`); `None` for a method that passes none (`sort`, `Array.from`)
/// or takes no callback.
pub(crate) fn receiver_position(method: &str) -> Option<usize> {
    iteration_fills(method)?.iter().position(|f| *f == Array)
}
