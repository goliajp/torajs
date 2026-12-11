//! §7.3.22 OrdinaryHasInstance for a class object that owns no
//! `prototype` entry (or owns an `undefined` one). %Proxy% is such an
//! object: the spec gives the Proxy constructor no `prototype`
//! property at all.
//!
//! Step 4 is a full property read rather than an immediate TypeError,
//! because the object's [[Prototype]] chain may still answer one —
//! `Function.prototype.prototype = proto` makes `P.prototype` that
//! object, and `o instanceof P` then walks against it.
//!
//! Reached only through the entry `__torajs_class_has_instance_inherited`,
//! so a program with no Proxy constructor value does not link it.

use core::ffi::c_void;

use crate::nanbox::{AnyValue, as_void_ptr};

/// Steps 3-7 over class object `cell`, in spec order: a non-object
/// left side answers `false` before the read, so the read and its
/// TypeError never happen for a primitive. Answers 1 for an instance,
/// 0 for not one or a pending throw. Called only through the entry
/// `__torajs_class_has_instance_inherited`, which `tr build` replaces
/// with a trap when no Proxy constructor value can exist.
///
/// # Safety
/// `v` is a valid AnyValue; `cell` is a live class-object dynobj.
// cold and out of line: a class with its own prototype never comes here
#[cold]
#[inline(never)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_class_has_instance_inherited_impl(
    v: AnyValue,
    cell: *mut c_void,
) -> i64 {
    unsafe {
        if !super::is_heap_object(v) {
            return 0;
        }
        let c = crate::nanbox_encode::__torajs_anyv_box_pointer(cell);
        // owned result; a getter that threw returns its sentinel, not a
        // reference, so the throw exit has nothing to release
        let p = crate::member_get_receiver::get_named(c, b"prototype");
        if super::__torajs_throw_check() != 0 {
            return 0;
        }
        if !crate::iter_zip_shared::av_is_object(p) {
            crate::nanbox_ffi::__torajs_anyv_rc_dec(p);
            super::__torajs_throw_type_error(
                c"Function has non-object prototype in instanceof check".as_ptr(),
            );
            return 0;
        }
        let out = super::proto_chain_reaches(v, as_void_ptr(p) as u64);
        crate::nanbox_ffi::__torajs_anyv_rc_dec(p);
        out as i64
    }
}
