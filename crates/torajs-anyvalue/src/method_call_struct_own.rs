//! `c.m(args…)` on a typed class instance whose expando dict owns an
//! `m` — the shadow arm of the typed method-call guard.
//!
//! An any-lane write (`(c as any).m = f`, `Object.assign(c, {m})`) or a
//! definer can give a class instance an own property named like one of
//! its class's methods, and §10.1.8.1 OrdinaryGet answers it before the
//! prototype's method. The compiled call site tests the dict for the
//! name and, on a hit, comes here instead of the static call. This entry
//! answers exactly that question — Get the own entry, Call it with the
//! instance as `this` (§7.3.14; a non-callable value is its TypeError) —
//! so the site does not reference the general any-lane method
//! dispatcher, whose unknown-name id would keep every builtin family's
//! arm in the artifact.
//!
//! The dict is consulted again here, after the arguments ran: when they
//! removed the entry, the class's own method answers through the struct
//! arm, as the any lane would.

use core::ffi::c_void;
use core::ptr::NonNull;

use torajs_rc::Tag;

use crate::nanbox::AnyValue;

/// `obj.<name>(args…)` with `obj`'s own expando entry under `name` as
/// the callee and `obj` as `this`; `mid` is the name's method id, used
/// only when the entry is gone and the class's method answers. The
/// result is owned per the boxed-value convention; a throw is left
/// pending for the caller's check.
///
/// # Safety
/// `obj` is a live `Tag::Obj` cell, `name` a live Str cell, and every
/// slot of `args` a live AnyValue the caller keeps alive across the
/// call.
pub(crate) unsafe fn own_method_call(
    obj: NonNull<c_void>,
    mid: i64,
    name: NonNull<u8>,
    args: &[u64],
) -> AnyValue {
    let ptr = obj.as_ptr();
    let recv = unsafe { crate::nanbox_encode::__torajs_anyv_box_from_pair(4, ptr as i64) };
    let (argv, argc) = (args.as_ptr(), args.len() as i64);
    let own = unsafe {
        crate::method_call_bag_expando::bag_expando_method(
            recv,
            ptr,
            Tag::Obj as u16,
            mid,
            name.as_ptr(),
            argv,
            argc,
        )
    };
    match own {
        Some(r) => r,
        None => unsafe {
            crate::dispatch_seam::__torajs_dispatch_struct_arm(
                recv,
                mid,
                name.as_ptr(),
                core::ptr::null_mut(),
                argv,
                argc,
            )
        },
    }
}

/// C face of [`own_method_call`].
///
/// # Safety
/// `obj` is a live `Tag::Obj` cell, `name` a live Str cell, and `argv`
/// holds `argc` live AnyValue slots (NULL when `argc` is 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_struct_own_method_call(
    obj: *mut c_void,
    mid: i64,
    name: *const u8,
    argv: *const u64,
    argc: i64,
) -> AnyValue {
    let args = match argc {
        0 => &[][..],
        n => unsafe { core::slice::from_raw_parts(argv, n as usize) },
    };
    let (obj, name) = unsafe {
        (
            NonNull::new_unchecked(obj),
            NonNull::new_unchecked(name.cast_mut()),
        )
    };
    unsafe { own_method_call(obj, mid, name, args) }
}
