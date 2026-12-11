//! Default resolution of the instanceof read over a class object that
//! owns no `prototype`: forward to torajs-anyvalue.

use core::ffi::c_void;

unsafe extern "C" {
    fn __torajs_class_has_instance_inherited_impl(v: u64, cell: *mut c_void) -> i64;
}

/// Default resolution of §7.3.22 OrdinaryHasInstance steps 3-7 for a
/// class object with no own `prototype` (torajs-anyvalue): a full
/// `Get` of `prototype`, then the chain walk. Answers 1 for an
/// instance, 0 for not one or a pending throw. Only
/// `__torajs_proxy_ctor_value` makes a class object without its own
/// `prototype`, so `tr build` stubs this entry with the trap pad
/// (fam 69) in a program in which that entry is not live.
///
/// # Safety
/// `v` is a valid AnyValue; `cell` is a live class-object dynobj.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_class_has_instance_inherited(v: u64, cell: *mut c_void) -> i64 {
    unsafe { __torajs_class_has_instance_inherited_impl(v, cell) }
}
