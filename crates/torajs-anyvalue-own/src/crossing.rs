//! The entries only a program whose checker admitted an instance of
//! one class into another calls: the write of an admitted heap value
//! and the by-name read that keeps a field's own cell. Their bodies are
//! torajs-anyvalue's, inline, so they are compiled into this member and
//! no other program links or walks them.

use core::ffi::c_void;

use torajs_anyvalue::cast_own_support::{any_member_set_admitted, obj_field_named_cell};
use torajs_anyvalue::nanbox::AnyValue;

/// `__torajs_any_member_set` for a heap value the checker admitted into
/// the field `key` of the receiver's class type.
///
/// # Safety
/// As `__torajs_any_member_set`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_member_set_admitted(
    recv_slot: *mut AnyValue,
    key: *mut c_void,
    tag: u64,
    value: u64,
    strict: i64,
) {
    unsafe { any_member_set_admitted(recv_slot, key, tag, value, strict) }
}

/// The cell `got` crossing into the field `key` of `inst`, with a
/// reference of its own; NULL when it does not cross.
///
/// # Safety
/// `inst` is a live object cell; `key` is a live Str cell; a cell
/// payload of `got` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_obj_field_named_cell(
    got: AnyValue,
    inst: *mut c_void,
    key: *const c_void,
    want: u64,
) -> *mut c_void {
    unsafe { obj_field_named_cell(got, inst, key, want) }
}
