//! The `Tag::ArrayBuffer` / `Tag::TypedArray` / `Tag::DataView`
//! receiver arm of [`crate::member_set`]: a numeric key is the typed
//! array's element store, every other key the lazy expando bag.

use core::ffi::c_void;

use super::set_expando_member;
use crate::member_set::__torajs_throw_type_error;

unsafe extern "C" {
    /// torajs-buffer — §10.4.5.5 [[Set]] (coerce first, store only on
    /// a valid index); 0 = refused (an immutable buffer), 1 = handled.
    fn __torajs_typedarray_index_set(
        recv: crate::nanbox::AnyValue,
        idx: f64,
        v: crate::nanbox::AnyValue,
    ) -> i64;
}

/// Buffer-family cell lazy props slots — mirrors of torajs-buffer
/// `arraybuffer.rs::PROPS_OFF` / `typedarray.rs::PROPS_OFF` (and of
/// `member_get_layout`'s read-side pair).
const MEMBER_SET_ARRAYBUFFER_PROPS_OFF: usize = 32;
const MEMBER_SET_TYPEDARRAY_PROPS_OFF: usize = 40;

/// `Tag::ArrayBuffer` / `Tag::TypedArray` receiver — the plain-assign
/// half of the view's ordinary-object face (§25.1 / §23.2): every
/// non-index key takes the expando write the get channel's bag-first
/// probe reads back. Numeric element stores never reach here — the
/// index-assign kernel owns §10.4.5.5 (`index_any_set`).
///
/// # Safety
/// `ptr` is a live buffer-family cell of `cell_tag`; `key` is a live
/// Str cell; `(tag, value)` carries the caller's +1 on heap payloads.
pub(crate) unsafe fn set_buffer_member(
    ptr: *mut c_void,
    cell_tag: u16,
    key: *mut c_void,
    tag: u64,
    value: u64,
    throw_on_refusal: bool,
) -> i64 {
    // §10.4.5.5 — a canonical numeric spelling on a typed array is
    // the ELEMENT face, never the bag: `ta["0"] = v` coerces and
    // stores like `ta[0] = v`, and an invalid index still coerces
    // (observably — tonumber-value-throws) and then drops the store.
    // The kernel owns that order.
    if cell_tag == torajs_rc::Tag::TypedArray as u16
        && let Some(n) = unsafe { crate::member_get_buffer::canonical_numeric_key(key) }
    {
        unsafe {
            let recv = crate::nanbox_encode::__torajs_anyv_box_pointer(ptr);
            let boxed = crate::nanbox_encode::__torajs_anyv_box_from_pair(tag as i64, value as i64);
            let wrote = __torajs_typedarray_index_set(recv, n, boxed);
            crate::nanbox_ffi::__torajs_anyv_rc_dec(boxed);
            if wrote == 0 && throw_on_refusal {
                __torajs_throw_type_error(
                    c"cannot assign to an element of a typed array over an immutable ArrayBuffer"
                        .as_ptr(),
                );
            }
            return wrote;
        }
    }
    let off = if cell_tag == torajs_rc::Tag::TypedArray as u16 {
        MEMBER_SET_TYPEDARRAY_PROPS_OFF
    } else {
        // ArrayBuffer and DataView share +32 by construction.
        MEMBER_SET_ARRAYBUFFER_PROPS_OFF
    };
    unsafe { set_expando_member(ptr, off, key, tag, value, throw_on_refusal) }
}
