//! The builtin-prototype change note every kernel that writes,
//! defines or deletes an own entry sends torajs-rc. An ordinary object
//! pays one filter-bit test inside the note; a `<Ctor>.prototype`
//! singleton gets its touched bit raised (and, for a write under a
//! method name, its patch bit), which is how readers learn that the
//! singleton no longer holds what its mint installed.
//!
//! The user-facing kernels (set, define, delete) call the user
//! flavour, which also reports the first write to a watched class
//! prototype (`DYNOBJ_HDR_FLAG_CLASS_WATCH`, torajs-rc `class_touched`).
//! The prologue's own defines (`__torajs_dynobj_define_plain`) call the
//! plain one, so the entries a class declares never count as a change.

use core::ffi::c_void;

unsafe extern "C" {
    /// torajs-rc — own-entry change note; the key cell is read only
    /// when `obj` is a singleton, and a null key is a delete.
    fn __torajs_builtin_proto_note_key(obj: *const c_void, key: *const c_void);
    /// torajs-rc — the same note for a user write, which also reports
    /// a watched class object.
    fn __torajs_builtin_proto_note_user_key(obj: *const c_void, key: *const c_void);
}

/// A write or define of `key` on `obj` by the prologue's own kernel.
///
/// # Safety
/// `obj` is a live dynobj; `key` is a live Str or Symbol cell.
#[inline(always)]
pub(crate) unsafe fn note_own_write(obj: *mut c_void, key: *const c_void) {
    unsafe { __torajs_builtin_proto_note_key(obj, key) }
}

/// A user write or define of `key` on `obj`.
///
/// # Safety
/// `obj` is a live dynobj; `key` is a live Str or Symbol cell.
#[inline(always)]
pub(crate) unsafe fn note_user_write(obj: *mut c_void, key: *const c_void) {
    unsafe { __torajs_builtin_proto_note_user_key(obj, key) }
}

/// A user delete on `obj`.
///
/// # Safety
/// `obj` is a live dynobj.
#[inline(always)]
pub(crate) unsafe fn note_user_delete(obj: *mut c_void) {
    unsafe { __torajs_builtin_proto_note_user_key(obj, core::ptr::null()) }
}
