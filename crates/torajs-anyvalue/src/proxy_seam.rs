//! The any lane's ordinary-object paths into the Proxy kernels, each
//! through a link seam.
//!
//! A member set, an index set, a `delete`, an `in` / `hasOwn` test and
//! an own-property define all branch on a Proxy-tagged receiver, and
//! called in-crate those branches keep the [[Set]] / [[HasProperty]]
//! / [[Delete]] / [[GetOwnProperty]] / [[DefineOwnProperty]] kernels
//! (and the trap and invariant machinery behind them) in every program
//! whose any lane can reach one. Here each branch calls an undefined
//! symbol whose default resolution (torajs-dispatch) forwards to the
//! `*_entry` kernel below; the link judgment shadows the seam with a
//! loud-reject stub when neither Proxy-making entry is live, since
//! then no cell can carry the tag the branch tests.
//!
//! A kernel's `Result<bool, ()>` crosses as 0 = pending throw (what
//! the reject stub answers too), 1 = false, 2 = true.

use core::ffi::c_void;

use crate::nanbox::AnyValue;

unsafe extern "C" {
    fn __torajs_proxy_set_slow(
        cell: *mut c_void,
        key: *mut c_void,
        value_tag: u64,
        value_bits: u64,
        receiver: AnyValue,
    ) -> i64;
    fn __torajs_proxy_has_slow(cell: *mut c_void, key: *const c_void) -> i64;
    fn __torajs_proxy_delete_slow(cell: *mut c_void, key: *const c_void, strict: i64) -> i64;
    fn __torajs_proxy_own_descriptor_slow(recv: AnyValue, key: *const c_void) -> AnyValue;
    fn __torajs_proxy_create_data_slow(
        recv: AnyValue,
        key: *mut c_void,
        tag: u64,
        value: u64,
    ) -> i64;
    fn __torajs_proxy_receiver_set_slow(
        recv: AnyValue,
        key: *mut c_void,
        tag: u64,
        value: u64,
    ) -> i64;
}

fn encode(r: Result<bool, ()>) -> i64 {
    match r {
        Err(()) => 0,
        Ok(b) => 1 + b as i64,
    }
}

fn decode(r: i64) -> Result<bool, ()> {
    if r == 0 { Err(()) } else { Ok(r == 2) }
}

/// [`crate::proxy_ops::set`] through its seam.
///
/// # Safety
/// As [`crate::proxy_ops::set`].
pub(crate) unsafe fn set(
    cell: *mut c_void,
    key: *mut c_void,
    value_tag: u64,
    value_bits: u64,
    receiver: AnyValue,
) -> Result<bool, ()> {
    decode(unsafe { __torajs_proxy_set_slow(cell, key, value_tag, value_bits, receiver) })
}

/// [`crate::proxy_ops::has`] through its seam.
///
/// # Safety
/// As [`crate::proxy_ops::has`].
pub(crate) unsafe fn has(cell: *mut c_void, key: *const c_void) -> Result<bool, ()> {
    decode(unsafe { __torajs_proxy_has_slow(cell, key) })
}

/// [`crate::proxy_ops::delete`] through its seam.
///
/// # Safety
/// As [`crate::proxy_ops::delete`].
pub(crate) unsafe fn delete(
    cell: *mut c_void,
    key: *const c_void,
    throw_on_refusal: bool,
) -> Result<bool, ()> {
    decode(unsafe { __torajs_proxy_delete_slow(cell, key, throw_on_refusal as i64) })
}

/// [`crate::proxy_own::__torajs_proxy_get_own_descriptor`] through its
/// seam.
///
/// # Safety
/// As the kernel.
pub(crate) unsafe fn own_descriptor(recv: AnyValue, key: *const c_void) -> AnyValue {
    unsafe { __torajs_proxy_own_descriptor_slow(recv, key) }
}

/// `crate::proxy_define::create_data_property` through its seam.
///
/// # Safety
/// As the kernel.
pub(crate) unsafe fn create_data_property(
    recv: AnyValue,
    key: *mut c_void,
    tag: u64,
    value: u64,
) -> i64 {
    unsafe { __torajs_proxy_create_data_slow(recv, key, tag, value) }
}

/// `crate::proxy_define::receiver_set_data` through its seam.
///
/// # Safety
/// As the kernel.
pub(crate) unsafe fn receiver_set_data(
    recv: AnyValue,
    key: *mut c_void,
    tag: u64,
    value: u64,
) -> i64 {
    unsafe { __torajs_proxy_receiver_set_slow(recv, key, tag, value) }
}

/// The set seam's default target.
///
/// # Safety
/// As [`crate::proxy_ops::set`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_set_entry(
    cell: *mut c_void,
    key: *mut c_void,
    value_tag: u64,
    value_bits: u64,
    receiver: AnyValue,
) -> i64 {
    encode(unsafe { crate::proxy_ops::set(cell, key, value_tag, value_bits, receiver) })
}

/// The has seam's default target.
///
/// # Safety
/// As [`crate::proxy_ops::has`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_has_entry(cell: *mut c_void, key: *const c_void) -> i64 {
    encode(unsafe { crate::proxy_ops::has(cell, key) })
}

/// The delete seam's default target.
///
/// # Safety
/// As [`crate::proxy_ops::delete`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_delete_entry(
    cell: *mut c_void,
    key: *const c_void,
    strict: i64,
) -> i64 {
    encode(unsafe { crate::proxy_ops::delete(cell, key, strict != 0) })
}

/// The create-data seam's default target.
///
/// # Safety
/// As `crate::proxy_define::create_data_property`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_create_data_entry(
    recv: AnyValue,
    key: *mut c_void,
    tag: u64,
    value: u64,
) -> i64 {
    unsafe { crate::proxy_define::create_data_property(recv, key, tag, value) }
}

/// The receiver-set seam's default target.
///
/// # Safety
/// As `crate::proxy_define::receiver_set_data`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proxy_receiver_set_entry(
    recv: AnyValue,
    key: *mut c_void,
    tag: u64,
    value: u64,
) -> i64 {
    unsafe { crate::proxy_define::receiver_set_data(recv, key, tag, value) }
}
