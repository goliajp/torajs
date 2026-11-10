//! Which layout rows a struct enumeration walks, and in what order.
//!
//! `struct_enum` owns the three walks (`Object.keys` / `values` /
//! `entries`); this file answers the two questions every walk asks
//! before it emits a row: the §10.1.11.1 order of the rows
//! (integer-index names first, ascending), and whether a row is the
//! second slot of a `get`/`set` pair that an earlier row already
//! emitted. torajs-anyvalue's JSON.stringify walk reads the same order
//! through `__torajs_struct_field_order_fill`.

use crate::struct_enum::StrSlice;
use crate::struct_reflect::slot_key;
use core::ffi::c_void;

unsafe extern "C" {
    // torajs-structmeta — read-side over __torajs_class_layouts.
    fn __torajs_struct_field_name(layout: *const c_void, idx: u32) -> StrSlice;
    fn __torajs_struct_field_count(layout: *const c_void) -> u32;
}

/// A private element's layout row (`#x` is stored as the field
/// `__priv_<C>__<x>`, `parser/private_refs.rs`). It is an entry of the
/// object's [[PrivateElements]], not a property (§6.2.10), so no
/// enumeration, descriptor or printing face may ever see it.
pub(crate) fn is_private_row(name: &[u8]) -> bool {
    name.starts_with(b"__priv_")
}

/// §10.1.11.1 OrdinaryOwnPropertyKeys over the layout rows: every
/// integer-index name first in ascending numeric order, then the rest
/// in declaration order (rotation 652 — `class C { b = 1; 10 = 2 }`
/// enumerated `b,10`; bun and the spec say `10,b`). The three walks
/// below and the expando fold's integer merge read the same order, so
/// an instance with and without an expando bag agrees with itself.
pub(crate) unsafe fn layout_field_order(layout: *const c_void, n: u32) -> Vec<u32> {
    let mut ints: Vec<(u64, u32)> = Vec::new();
    let mut rest: Vec<u32> = Vec::with_capacity(n as usize);
    for i in 0..n {
        let name = unsafe { __torajs_struct_field_name(layout, i) };
        let (kp, klen) = unsafe { slot_key(name.ptr, name.len) };
        let bytes = unsafe { core::slice::from_raw_parts(kp, klen) };
        if is_private_row(bytes) {
            continue;
        }
        match crate::arr_reflect::canonical_index(bytes) {
            Some(v) => ints.push((v, i)),
            None => rest.push(i),
        }
    }
    ints.sort_by_key(|(v, _)| *v);
    ints.into_iter().map(|(_, i)| i).chain(rest).collect()
}

/// [`layout_field_order`], each row paired with the row visited
/// before it (what [`int_span_before`] reads).
pub(crate) unsafe fn layout_rows_with_prev(
    layout: *const c_void,
    n: u32,
) -> impl Iterator<Item = (u32, Option<u32>)> {
    let order = unsafe { layout_field_order(layout, n) };
    (0..order.len()).map(move |k| (order[k], k.checked_sub(1).map(|p| order[p])))
}

/// The array index a layout row's property name spells.
unsafe fn row_index(layout: *const c_void, i: u32) -> Option<u64> {
    let name = unsafe { __torajs_struct_field_name(layout, i) };
    let (kp, klen) = unsafe { slot_key(name.ptr, name.len) };
    crate::arr_reflect::canonical_index(unsafe { core::slice::from_raw_parts(kp, klen) })
}

/// Which integer-index expandos a walk over [`layout_field_order`]
/// emits right before `row`, `prev` being the row it visited before:
/// those above the previous integer name and below this row's, so the
/// two merge ascending; the first non-integer row takes every one above
/// the last integer name, and the rows after it none (`None`). The
/// bounds are exclusive, `None` meaning unbounded.
///
/// # Safety
/// `layout` is a live layout entry and `row` / `prev` rows of it.
pub(crate) unsafe fn int_span_before(
    layout: *const c_void,
    row: u32,
    prev: Option<u32>,
) -> Option<(Option<u64>, Option<u64>)> {
    let above = prev.and_then(|p| unsafe { row_index(layout, p) });
    if prev.is_some() && above.is_none() {
        return None;
    }
    Some((above, unsafe { row_index(layout, row) }))
}

/// Whether the span [`int_span_before`] / [`int_span_tail`] answered
/// holds the array index `v`.
pub(crate) fn span_holds(span: Option<(Option<u64>, Option<u64>)>, v: u64) -> bool {
    span.is_some_and(|(a, b)| a.is_none_or(|a| v > a) && b.is_none_or(|b| v < b))
}

/// [`int_span_before`] past the last row: every integer-index expando
/// above the greatest integer name when no row has another name, else
/// none.
///
/// # Safety
/// `layout` is null or a live layout entry.
pub(crate) unsafe fn int_span_tail(layout: *const c_void) -> Option<(Option<u64>, Option<u64>)> {
    let mut above = None;
    let n = if layout.is_null() {
        0
    } else {
        unsafe { __torajs_struct_field_count(layout) }
    };
    for i in 0..n {
        let name = unsafe { __torajs_struct_field_name(layout, i) };
        let (kp, klen) = unsafe { slot_key(name.ptr, name.len) };
        let bytes = unsafe { core::slice::from_raw_parts(kp, klen) };
        if !is_private_row(bytes) {
            above = above.max(Some(crate::arr_reflect::canonical_index(bytes)?));
        }
    }
    Some((above, None))
}

/// The same order handed across the ABI: `out` receives the property
/// rows' slot indices in §10.1.11.1 order and the count is the answer
/// (private rows are not written, so it can be less than `n`).
/// torajs-anyvalue's JSON.stringify walk serializes declared fields
/// and cannot see this crate's Rust items.
///
/// # Safety
/// `layout` is a live layout entry with `n` rows; `out` points at `n`
/// writable `u32`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_struct_field_order_fill(
    layout: *const c_void,
    n: u32,
    out: *mut u32,
) -> u32 {
    let order = unsafe { layout_field_order(layout, n) };
    for (k, &i) in order.iter().enumerate() {
        unsafe { out.add(k).write(i) };
    }
    order.len() as u32
}

/// Whether an earlier slot already enumerated `key` — a `get`/`set`
/// pair occupies two layout slots but is one own property, so the
/// second one is skipped.
pub(crate) unsafe fn key_already_emitted(
    layout: *const c_void,
    upto: u32,
    key: (*const u8, usize),
) -> bool {
    let mut j = 0;
    while j < upto {
        let prev = unsafe { __torajs_struct_field_name(layout, j) };
        let (p, plen) = unsafe { slot_key(prev.ptr, prev.len) };
        if plen == key.1
            && (key.1 == 0
                || unsafe {
                    core::slice::from_raw_parts(p, plen)
                        == core::slice::from_raw_parts(key.0, key.1)
                })
        {
            return true;
        }
        j += 1;
    }
    false
}
