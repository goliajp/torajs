//! One expando entry row of a struct cell's block. Moved out of
//! [`super`] whole.

use core::ffi::c_void;

use crate::obj_own_keys_key_shape::key_canonical_index;

use super::{
    __torajs_anyv_box_from_pair, __torajs_dynobj_get_tag, __torajs_dynobj_get_value,
    __torajs_dynobj_iter_flags, __torajs_dynobj_iter_key, __torajs_inspect_line_add,
    __torajs_key_cell_inspect_hidden, __torajs_key_cell_print_len, __torajs_print_anyv_inline_at,
    __torajs_print_str_cell_as_key, open_row, put_bytes, put_indent, shadowed,
};

/// One expando entry row — `key: value`; the pair
/// read is a borrow, boxed for the inline printer with zero rc
/// traffic. The row opens the block if nothing printed yet.
///
/// # Safety
/// `props` is the live expando dynobj of the struct being printed
/// and `pi` a dense-entry index from its print order.
pub(super) unsafe fn put_expando_row(
    props: *const c_void,
    pi: u64,
    nearer: &[*const c_void],
    indent: u32,
    any_emitted: &mut bool,
    (slow, own): (i32, i32),
) {
    let key = unsafe { __torajs_dynobj_iter_key(props, pi) };
    if key.is_null() {
        return;
    }
    let flags = unsafe { __torajs_dynobj_iter_flags(props, pi) };
    if unsafe { __torajs_key_cell_inspect_hidden(key, flags, slow, own) } != 0 {
        return;
    }
    if !nearer.is_empty() && unsafe { shadowed(nearer, key.cast()) } {
        return;
    }
    unsafe { open_row(indent, any_emitted) };
    // Line accounting counts the key's code units (bun adds
    // str.length); the key itself goes through the shared key
    // writer, like a dynobj key (a Symbol expando prints as
    // `[Symbol(desc)]`).
    let klen = unsafe { __torajs_key_cell_print_len(key) };
    unsafe { put_indent(indent + 2) };
    unsafe { __torajs_print_str_cell_as_key(key) };
    unsafe { put_bytes(b": ") };
    unsafe { __torajs_inspect_line_add(klen + 2) };
    // The kernel keys by the live Str CELL (fnprops' `*const u8`
    // spelling is the same pointer).
    let etag = unsafe { __torajs_dynobj_get_tag(props, key.cast::<u8>()) };
    let eval = unsafe { __torajs_dynobj_get_value(props, key.cast::<u8>()) };
    let anyv = unsafe { __torajs_anyv_box_from_pair(etag as i64, eval as i64) };
    unsafe { __torajs_print_anyv_inline_at(anyv, indent + 2) };
}

/// The leading run of `idx` (array-index expando rows, ascending) that
/// prints before the layout row whose key `row` spells: the indices
/// below its own when it is an array index, all of them before any
/// other row or past the last (`None`). Answers the rows still owed.
/// A dict entry under a name the layout declares is the field's
/// attribute sidecar / shadow (RFC 20260806 / 20260915), never a second
/// own property: the layout row prints it.
///
/// # Safety
/// `cell` is a live `Tag::Obj` cell, `props` its expando dict and `idx`
/// indices from its print order; `row` points at `len` readable bytes.
pub(super) unsafe fn put_index_rows<'a>(
    (cell, props, row): (*const c_void, *const c_void, Option<(*const u8, usize)>),
    idx: &'a [u64],
    (nearer, indent, any_emitted, walk): (&[*const c_void], u32, &mut bool, (i32, i32)),
) -> &'a [u64] {
    if idx.is_empty() {
        return idx;
    }
    let below = row.and_then(|(p, len)| {
        let bytes = if p.is_null() {
            &[][..]
        } else {
            unsafe { core::slice::from_raw_parts(p, len) }
        };
        crate::arr_reflect::canonical_index(bytes)
    });
    let n = idx
        .iter()
        .take_while(|&&pi| {
            let key = unsafe { __torajs_dynobj_iter_key(props, pi) };
            below.is_none_or(|b| {
                key.is_null() || unsafe { key_canonical_index(key) }.is_some_and(|v| v < b)
            })
        })
        .count();
    for &pi in &idx[..n] {
        if unsafe { crate::struct_field_attrs::expando_key_declared(cell, props, pi) } {
            continue;
        }
        unsafe { put_expando_row(props, pi, nearer, indent, any_emitted, walk) };
    }
    &idx[n..]
}
