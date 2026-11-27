//! What an array iteration hands each parameter of its callback. The
//! width analysis (which parameter the elements land in) and the
//! lowering (which arguments may meet a typed slot as `any`) both read
//! this one table.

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

/// The arguments `method` calls its callback with, in order.
pub(crate) fn lane_fills(method: &str) -> &'static [Fill] {
    use Fill::*;
    match method {
        "reduce" | "reduceRight" => &[Acc, Elem, Index, Array],
        // §23.1.3.30.2 SortCompare «x, y»
        "sort" | "toSorted" => &[Elem, Elem],
        // §23.1.2.1 step 5.e «kValue, k»
        "from" => &[Elem, Index],
        _ => &[Elem, Index, Array],
    }
}

/// The first parameter `method` hands an element to.
pub(crate) fn elem_position(method: &str) -> Option<usize> {
    lane_fills(method).iter().position(|f| *f == Fill::Elem)
}
