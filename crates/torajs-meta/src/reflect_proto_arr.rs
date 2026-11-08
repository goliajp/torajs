//! A re-parented array's [[Prototype]] link. The link lives in the
//! array's props bag as the dynobj user-[[Prototype]] entry, the
//! carrier a function value uses; an explicit null is the bag's
//! null-proto bit.

use core::ffi::c_void;

use crate::reflect::{DYNOBJ_HDR_FLAG_NULL_PROTO, VALUE_NULL_IMM};

unsafe extern "C" {
    /// torajs-anyvalue — borrowed user-[[Prototype]] cell of a dynobj
    /// (NULL = no link / null-proto).
    fn __torajs_dynobj_user_proto(dynobj: *const c_void) -> *mut c_void;
}

/// The link, borrowed: `0` when the array keeps its builtin chain,
/// `VALUE_NULL_IMM` for an explicit null, else the parent cell. A bag
/// whose header never recorded a link answers without a lookup.
///
/// # Safety
/// `arr` is a live `Tag::Arr` heap cell.
pub(crate) unsafe fn arr_user_proto_borrowed(arr: *const c_void) -> u64 {
    let props = unsafe { *(arr.cast::<u8>().add(torajs_abi::arr::ARR_PROPS_OFF) as *const u64) }
        as *const c_void;
    if props.is_null() {
        return 0;
    }
    let flags = unsafe { (props.cast::<u8>().add(6) as *const u16).read() };
    if flags & DYNOBJ_HDR_FLAG_NULL_PROTO != 0 {
        return VALUE_NULL_IMM;
    }
    if flags & torajs_abi::dynobj::DYNOBJ_HDR_FLAG_PROTO_LINK == 0 {
        return 0;
    }
    unsafe { __torajs_dynobj_user_proto(props) as u64 }
}
