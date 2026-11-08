//! A `fetch` `Response` read through an `any` slot: the members the
//! typed lane lowers to loads off the cell (`status`, `text()`), here
//! answered by the any-lane member read and method call. The other
//! members a Response has (`ok`, `statusText`, `url`, `headers`,
//! `json()`, …) are not modelled yet: reading or calling one throws a
//! TypeError saying so, rather than answering undefined.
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
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
}

/// The Fetch standard's Response members other than `status` and
/// `text`, which this cell does not carry yet.
const UNSUPPORTED: &[&[u8]] = &[
    b"ok",
    b"statusText",
    b"url",
    b"headers",
    b"redirected",
    b"type",
    b"body",
    b"bodyUsed",
    b"json",
    b"arrayBuffer",
    b"blob",
    b"bytes",
    b"formData",
    b"clone",
];

/// # Safety
/// `key` is a live Str cell.
unsafe fn unsupported(key: *const c_void) -> bool {
    let bytes = unsafe { crate::prop_has::key_bytes(key) };
    UNSUPPORTED.contains(&bytes.as_bytes())
}

unsafe fn throw_unsupported() {
    unsafe {
        __torajs_throw_type_error(c"this Response member is not supported yet".as_ptr());
    }
}

/// The own face a member read answers, as a borrow-shaped
/// `(tag, value)` pair; `None` for a key the cell does not carry. A
/// member not modelled yet answers undefined here and throws in
/// [`response_unsupported_read`], which the tag channel runs first.
///
/// # Safety
/// `ptr` is a live Response cell; `key` is a live Str cell.
pub(crate) unsafe fn response_own_pair(ptr: *mut c_void, key: *const c_void) -> Option<(u64, u64)> {
    if unsafe { crate::prop_has::key_is(key, b"status") } {
        let status = unsafe { (ptr.cast::<u8>().add(STATUS_OFF) as *const i64).read() };
        return Some((AnySlotTag::F64 as u64, (status as f64).to_bits()));
    }
    if unsafe { unsupported(key) } {
        return Some((AnySlotTag::Undef as u64, 0));
    }
    None
}

/// Throws when `key` names a member not modelled yet; the tag channel
/// of the member read calls it, the value channel only reads.
///
/// # Safety
/// `key` is a live Str cell.
pub(crate) unsafe fn response_unsupported_read(key: *const c_void) {
    if unsafe { unsupported(key) } {
        unsafe { throw_unsupported() };
    }
}

/// The dispatcher's seam-arm face of [`response_method`].
///
/// # Safety
/// `recv` boxes a live Response cell; `name_str` is NULL or a live Str
/// cell.
pub(crate) unsafe extern "C" fn response_arm(
    recv: AnyValue,
    _mid: i64,
    name_str: *const u8,
    _recv_slot: *mut u64,
    _argv: *const u64,
    _argc: i64,
) -> AnyValue {
    unsafe { response_method(crate::nanbox::as_void_ptr(recv), name_str) }
}

/// `response.text()` on an any receiver: a promise of the body, owned
/// by the caller. A member not modelled yet throws; any other name
/// floats the no-such-method sentinel.
///
/// # Safety
/// `ptr` is a live Response cell; `name_str` is NULL or a live Str
/// cell.
unsafe fn response_method(ptr: *mut c_void, name_str: *const u8) -> AnyValue {
    if name_str.is_null() {
        return crate::method_call::ANY_METHOD_NO_SUCH;
    }
    if !unsafe { crate::prop_has::key_is(name_str.cast(), b"text") } {
        if unsafe { unsupported(name_str.cast()) } {
            unsafe { throw_unsupported() };
            return crate::nanbox::VALUE_UNDEFINED;
        }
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
