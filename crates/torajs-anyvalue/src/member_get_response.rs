//! A `fetch` `Response` cell read through an `any` slot. The members
//! live with the cell in `torajs-fetch`, which installs them here
//! ([`__torajs_response_face`]) when it builds a cell, so a program
//! that never fetches carries none of them: the `Tag::Response` arms
//! only ask the face.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering};

use crate::nanbox::AnyValue;

/// The members of a Response cell, as `torajs-fetch` answers them.
#[repr(C)]
pub struct ResponseFace {
    /// The own member named by the WTF-8 bytes `key[..len]`, written
    /// to `out` as a borrow-shaped `(tag, value)` pair (the cell keeps
    /// the stake); false for a name the cell does not carry.
    pub member:
        unsafe extern "C" fn(cell: *mut c_void, key: *const u8, len: usize, out: *mut u64) -> bool,
    /// The method named by `name[..len]` called with no argument, its
    /// boxed result written to `out` and owned by the caller; false for
    /// a name the cell has no method for.
    pub call: unsafe extern "C" fn(
        cell: *mut c_void,
        name: *const u8,
        len: usize,
        out: *mut AnyValue,
    ) -> bool,
}

/// The face `torajs-fetch` installs before it hands out a cell; null in
/// a program that never built one.
#[unsafe(no_mangle)]
pub static __torajs_response_face: AtomicPtr<ResponseFace> = AtomicPtr::new(core::ptr::null_mut());

fn face() -> Option<&'static ResponseFace> {
    // SAFETY: only ever a pointer to a `static` face
    unsafe { __torajs_response_face.load(Ordering::Relaxed).as_ref() }
}

/// The own face a member read answers, as a borrow-shaped
/// `(tag, value)` pair; `None` for a key the cell does not carry.
///
/// # Safety
/// `ptr` is a live Response cell; `key` is a live Str cell.
pub(crate) unsafe fn response_own_pair(ptr: *mut c_void, key: *const c_void) -> Option<(u64, u64)> {
    let face = face()?;
    let key = unsafe { crate::prop_has::key_bytes(key) };
    let key = key.as_bytes();
    let mut out = [0u64; 2];
    unsafe { (face.member)(ptr, key.as_ptr(), key.len(), out.as_mut_ptr()) }
        .then_some((out[0], out[1]))
}

/// The dispatcher's seam-arm face of a method call on a Response:
/// whatever the cell answers, else the no-such-method sentinel.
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
    let Some(face) = face().filter(|_| !name_str.is_null()) else {
        return crate::method_call::ANY_METHOD_NO_SUCH;
    };
    let name = unsafe { crate::prop_has::key_bytes(name_str.cast()) };
    let name = name.as_bytes();
    let cell = crate::nanbox::as_void_ptr(recv);
    let mut out = crate::nanbox::VALUE_UNDEFINED;
    if unsafe { (face.call)(cell, name.as_ptr(), name.len(), &mut out) } {
        out
    } else {
        crate::method_call::ANY_METHOD_NO_SUCH
    }
}
