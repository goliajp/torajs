//! One expando entry row of a struct cell's block. Moved out of
//! [`super`] whole.

use core::ffi::c_void;

use super::{
    __torajs_anyv_box_from_pair, __torajs_dynobj_get_tag, __torajs_dynobj_get_value,
    __torajs_dynobj_iter_flags, __torajs_dynobj_iter_key, __torajs_inspect_line_add,
    __torajs_key_cell_inspect_hidden, __torajs_key_cell_print_len, __torajs_print_anyv_inline_at,
    __torajs_print_str_cell_as_key, open_row, put_bytes, put_indent, shadowed,
};

/// One expando entry row — `key: value`, enumerable or not; the pair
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
    slow: i32,
) {
    let key = unsafe { __torajs_dynobj_iter_key(props, pi) };
    if key.is_null() {
        return;
    }
    let flags = unsafe { __torajs_dynobj_iter_flags(props, pi) };
    if unsafe { __torajs_key_cell_inspect_hidden(key, flags, slow) } != 0 {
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
