//! A `fetch` `Response` read through an `any` slot: the members the
//! typed lane lowers to loads off the cell (`status`, `text()`), here
//! answered by the any-lane member read and method call.
//!
//! Reached only from the `Tag::Response` arms, so a program that never
//! holds a Response in an `any` slot runs none of it.

use core::ffi::c_void;

use torajs_abi::response::{BODY_OFF, STATUS_OFF};
use torajs_rc::AnySlotTag;

use crate::nanbox::AnyValue;

unsafe extern "C" {
    /// torajs-promise — a promise fulfilled with the boxed value,
    /// which it takes over.
    fn __torajs_promise_resolve_any(bits: i64) -> *mut c_void;
}

/// The own face a member read answers, as a borrow-shaped
/// `(tag, value)` pair; `None` for a key the cell does not carry.
///
/// # Safety
/// `ptr` is a live Response cell; `key` is a live Str cell.
pub(crate) unsafe fn response_own_pair(ptr: *mut c_void, key: *const c_void) -> Option<(u64, u64)> {
    if unsafe { crate::prop_has::key_is(key, b"status") } {
        let status = unsafe { (ptr.cast::<u8>().add(STATUS_OFF) as *const i64).read() };
        return Some((AnySlotTag::F64 as u64, (status as f64).to_bits()));
    }
    None
}

/// `response.text()` on an any receiver: a promise of the body, owned
/// by the caller. Any other name floats the no-such-method sentinel.
///
/// # Safety
/// `ptr` is a live Response cell; `name_str` is NULL or a live Str
/// cell.
pub(crate) unsafe fn response_method(ptr: *mut c_void, name_str: *const u8) -> AnyValue {
    if name_str.is_null() || !unsafe { crate::prop_has::key_is(name_str.cast(), b"text") } {
        return crate::method_call::ANY_METHOD_NO_SUCH;
    }
    unsafe {
        let body = (ptr.cast::<u8>().add(BODY_OFF) as *const *mut c_void).read();
        // the promise holds its own reference on the body
        torajs_rc::__torajs_rc_inc(body);
        let boxed = crate::nanbox_encode::__torajs_anyv_box_pointer(body);
        let promise = __torajs_promise_resolve_any(boxed as i64);
        crate::nanbox_encode::__torajs_anyv_box_pointer(promise)
    }
}
