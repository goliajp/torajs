//! Default resolutions of the any lane's Proxy seams
//! (`torajs-anyvalue/src/proxy_seam.rs`): each forwards to its kernel
//! entry. The link judgment stubs them when neither Proxy-making entry
//! is live.

use core::ffi::c_void;

unsafe extern "C" {
    fn __torajs_proxy_set_entry(
        cell: *mut c_void,
        key: *mut c_void,
        value_tag: u64,
        value_bits: u64,
        receiver: u64,
    ) -> i64;
    fn __torajs_proxy_has_entry(cell: *mut c_void, key: *const c_void) -> i64;
    fn __torajs_proxy_delete_entry(cell: *mut c_void, key: *const c_void, strict: i64) -> i64;
    fn __torajs_proxy_get_own_descriptor(recv: u64, key: *const c_void) -> u64;
    fn __torajs_proxy_create_data_entry(recv: u64, key: *mut c_void, tag: u64, value: u64) -> i64;
    fn __torajs_proxy_receiver_set_entry(recv: u64, key: *mut c_void, tag: u64, value: u64) -> i64;
}

/// §10.5.9 [[Set]] on a Proxy.
///
/// # Safety
/// `cell` is a live Proxy cell; `key` a live Str or Symbol cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_set_slow(
    cell: *mut c_void,
    key: *mut c_void,
    value_tag: u64,
    value_bits: u64,
    receiver: u64,
) -> i64 {
    unsafe { __torajs_proxy_set_entry(cell, key, value_tag, value_bits, receiver) }
}

/// §10.5.7 [[HasProperty]] on a Proxy.
///
/// # Safety
/// `cell` is a live Proxy cell; `key` a live Str or Symbol cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_has_slow(cell: *mut c_void, key: *const c_void) -> i64 {
    unsafe { __torajs_proxy_has_entry(cell, key) }
}

/// §10.5.10 [[Delete]] on a Proxy.
///
/// # Safety
/// `cell` is a live Proxy cell; `key` a live Str or Symbol cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_delete_slow(
    cell: *mut c_void,
    key: *const c_void,
    strict: i64,
) -> i64 {
    unsafe { __torajs_proxy_delete_entry(cell, key, strict) }
}

/// §10.5.5 [[GetOwnProperty]] on a Proxy.
///
/// # Safety
/// `recv` is a live Proxy AnyValue; `key` a live Str or Symbol cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_own_descriptor_slow(recv: u64, key: *const c_void) -> u64 {
    unsafe { __torajs_proxy_get_own_descriptor(recv, key) }
}

/// §7.3.5 CreateDataProperty on a Proxy.
///
/// # Safety
/// `recv` is a live Proxy AnyValue; `key` a live key cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_create_data_slow(
    recv: u64,
    key: *mut c_void,
    tag: u64,
    value: u64,
) -> i64 {
    unsafe { __torajs_proxy_create_data_entry(recv, key, tag, value) }
}

/// §10.1.9.2 steps 2.c-e with a Proxy receiver.
///
/// # Safety
/// `recv` is a live Proxy AnyValue; `key` a live key cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_receiver_set_slow(
    recv: u64,
    key: *mut c_void,
    tag: u64,
    value: u64,
) -> i64 {
    unsafe { __torajs_proxy_receiver_set_entry(recv, key, tag, value) }
}
