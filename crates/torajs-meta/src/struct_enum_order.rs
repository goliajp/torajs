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
    fn __torajs_struct_layout_lookup(class_tag: u32) -> *const c_void;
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

/// The row [`layout_field_order`] puts first for the struct cell
/// `cell` (the least integer-index name, else the first other property
/// row), `None` when its layout has no property row.
///
/// # Safety
/// `cell` is a live `Tag::Obj` cell.
pub(crate) unsafe fn first_visited_row(cell: *const c_void) -> Option<u32> {
    let class_tag = unsafe { cell.cast::<u8>().add(8).cast::<u32>().read() };
    let layout = unsafe { __torajs_struct_layout_lookup(class_tag) };
    if layout.is_null() {
        return None;
    }
    let mut least: Option<(u64, u32)> = None;
    let mut first_rest = None;
    for i in 0..unsafe { __torajs_struct_field_count(layout) } {
        let name = unsafe { __torajs_struct_field_name(layout, i) };
        let (kp, klen) = unsafe { slot_key(name.ptr, name.len) };
        let bytes = unsafe { core::slice::from_raw_parts(kp, klen) };
        if is_private_row(bytes) {
            continue;
        }
        match crate::arr_reflect::canonical_index(bytes) {
            Some(v) if least.is_none_or(|(l, _)| v < l) => least = Some((v, i)),
            Some(_) => {}
            None => first_rest = first_rest.or(Some(i)),
        }
    }
    least.map(|(_, i)| i).or(first_rest)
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
