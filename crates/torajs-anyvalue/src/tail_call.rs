//! The any-lane half of a call in tail position (§15.10.3
//! PrepareForTailCall): the runtime resolves the callee, the compiled
//! caller jumps.
//!
//! [`__torajs_any_call`] calls the boxed adapter from its own frame,
//! so a strict `return f(x)` through it grows the machine stack by a
//! Rust frame per hop whatever the caller does. A tail-position site
//! instead stores its arguments in [`__torajs_tail_argv`], asks
//! [`__torajs_any_tail_entry`] for the address to enter, and calls it
//! with `(callee, __torajs_tail_argv, argc)` as the last thing it does,
//! which codegen emits as a jump. The argv cannot live in the caller's
//! frame: the frame is gone once the caller jumps.
//!
//! Every argument the site stores is an immediate or an immortal
//! cell, so nothing is left for the caller to release after the call.
//! The callee keeps the borrowed convention every body has. A callee
//! held outside the caller's frame (a parameter, a capture, a global)
//! comes borrowed, as it does to an ordinary call, and a plain closure
//! is entered directly. A callee the frame held comes with the site's
//! reference, which must outlive the call: whoever else holds the
//! closure can let go of it while it runs. That one goes through
//! [`tail_shim_owned`], which makes the ordinary call and releases the
//! reference after it, unless it is a closure of a function with an
//! owned copy (torajs-core `ssa_lower_tail_call::own`): the copy takes the
//! reference over and releases it before it leaves itself
//! ([`__torajs_any_tail_entry_own`]).
//!
//! Single-threaded JS runtime: the argv is a `static mut` read and
//! written by direct index only (the template-object cache's
//! convention); the multi-thread retrofit rides with the rest of the
//! runtime registries.

use crate::method_call::{MAX_BOXED_ARGS, closure_boxed_entry, recv_first_shift};
use crate::method_call_closure_dispatch::__torajs_any_call;
use core::ffi::c_void;

use torajs_rc::Tag;

use crate::nanbox::{AnyValue, VALUE_UNDEFINED, as_void_ptr, is_cell};

/// The argv of the call a tail-position site makes, `MAX_BOXED_ARGS`
/// wide because a boxed adapter reads its whole param count. Every
/// adapter loads its slots before it runs anything that can reach
/// another tail-position site.
#[unsafe(no_mangle)]
pub static mut __torajs_tail_argv: [u64; MAX_BOXED_ARGS] = [VALUE_UNDEFINED; MAX_BOXED_ARGS];

/// The entry a tail-position site calls with `(recv, argv, argc)`:
/// [`tail_shim_owned`] when the site holds a reference on `recv`
/// (`owned` non-zero), else `recv`'s boxed adapter when it is a plain
/// closure, else [`tail_shim`]. Pads the argv past `argc` with
/// `undefined`.
///
/// # Safety
/// The site owns one reference on `recv` exactly when `owned` is
/// non-zero; `argc` is at most `MAX_BOXED_ARGS` and the first `argc`
/// argv slots are stored.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_tail_entry(recv: AnyValue, argc: i64, owned: i64) -> u64 {
    unsafe {
        let mut i = argc.max(0) as usize;
        while i < MAX_BOXED_ARGS {
            __torajs_tail_argv[i] = VALUE_UNDEFINED;
            i += 1;
        }
        if owned != 0 {
            return tail_shim_owned as *const () as u64;
        }
        plain_closure_entry(recv).unwrap_or(tail_shim as *const () as u64)
    }
}

/// [`__torajs_any_tail_entry`] for a site holding a reference on
/// `recv` whose function has an owned entry: `own` when `recv` is a
/// plain closure of `body` (the function whose cell `+8` word is
/// `body`), which then takes the site's reference over and releases
/// it before its own tail call; [`tail_shim_owned`] for anything else.
///
/// # Safety
/// As [`__torajs_any_tail_entry`] with `owned` non-zero; `own` is the
/// owned entry of `body`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_tail_entry_own(
    recv: AnyValue,
    argc: i64,
    body: u64,
    own: u64,
) -> u64 {
    unsafe {
        let shim = __torajs_any_tail_entry(recv, argc, 1);
        if plain_closure_entry(recv).is_some() && closure_body(recv) == body {
            return own;
        }
        shim
    }
}

/// Resolve the tail-position method call `recv.name(args…)` without
/// making it, answering the value the site enters with, owned by the
/// site; `recv` is borrowed. Pads the argv past `argc`.
///
/// When `recv` is an ordinary object whose own data property `name`
/// holds a plain closure of `body`, the method call would enter that
/// closure without its receiver (`method_call_dynobj`), so the answer
/// is the closure, which the site enters through the owned copy of
/// `body`. Anything else answers `recv`, which the site hands to
/// [`__torajs_any_tail_method_shim`].
/// `mid` is the shim's method id, carried here for the link's
/// dispatch judgment, which reads it off this call.
///
/// # Safety
/// `name` is the interned key Str the ordinary call passes; `argc` is
/// at most `MAX_BOXED_ARGS`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_tail_method(
    recv: AnyValue,
    _mid: i64,
    name: *const u8,
    argc: i64,
    body: u64,
) -> AnyValue {
    unsafe {
        __torajs_any_tail_entry(recv, argc, 1);
        let answer = match own_data_closure(recv, name) {
            Some(f) if closure_body(f) == body => f,
            _ => recv,
        };
        crate::nanbox_ffi::__torajs_anyv_rc_inc(answer);
        answer
    }
}

/// The plain closure `recv`'s own data property `name` holds, when
/// `recv` is an ordinary object (no Proxy).
unsafe fn own_data_closure(recv: AnyValue, name: *const u8) -> Option<AnyValue> {
    unsafe extern "C" {
        fn __torajs_dynobj_get_tag(obj: *const c_void, key: *const c_void) -> u64;
        fn __torajs_dynobj_get_value(obj: *const c_void, key: *const c_void) -> u64;
    }
    unsafe {
        if !is_cell(recv) || crate::proxy::is_proxy(recv) {
            return None;
        }
        let obj = as_void_ptr(recv);
        if (obj.cast::<u8>().add(4) as *const u16).read() != Tag::DynObj as u16 {
            return None;
        }
        let key = name as *const c_void;
        // 4 = a heap cell stored as a data property
        if __torajs_dynobj_get_tag(obj, key) != 4 {
            return None;
        }
        let f = __torajs_dynobj_get_value(obj, key);
        let cell = as_void_ptr(f);
        let reified = crate::method_value::builtin_method_mid(cell).is_some()
            || crate::method_value_class::class_method_adapter(cell).is_some();
        (!reified && plain_closure_entry(f).is_some()).then_some(f)
    }
}

/// The ordinary method call `recv.name(args…)` over the receiver
/// reference [`__torajs_any_tail_method`] took, released after it. The
/// site passes the method past the adapter ABI's three arguments,
/// which an adapter never reads. The argv is copied out first: the
/// call can run another tail-position site.
///
/// # Safety
/// As [`crate::method_call::__torajs_any_method_call`]; the site owns
/// one reference on `recv`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_tail_method_shim(
    recv: AnyValue,
    argv: *const u64,
    argc: i64,
    mid: i64,
    name: *const u8,
) -> AnyValue {
    unsafe {
        let mut buf = [VALUE_UNDEFINED; MAX_BOXED_ARGS];
        let n = (argc.max(0) as usize).min(MAX_BOXED_ARGS);
        for (i, slot) in buf.iter_mut().enumerate().take(n) {
            *slot = *argv.add(i);
        }
        // the variable slot the ordinary call names is gone with the
        // caller's frame; a receiver cell never moves
        let mut slot = recv;
        let out = crate::method_call::__torajs_any_method_call(
            recv,
            mid,
            name,
            0,
            &mut slot,
            buf.as_ptr(),
            argc,
        );
        crate::nanbox_ffi::__torajs_anyv_rc_dec(recv);
        out
    }
}

/// The body a closure cell's call enters (the cell's `+8` word).
///
/// # Safety
/// `recv` is a live closure cell.
unsafe fn closure_body(recv: AnyValue) -> u64 {
    unsafe {
        (crate::nanbox::as_void_ptr(recv) as *const u8)
            .add(8)
            .cast::<u64>()
            .read()
    }
}

/// The adapter of a closure [`__torajs_any_call`] would enter with the
/// argv untouched: no Proxy, no class face, no receiver shift.
unsafe fn plain_closure_entry(recv: AnyValue) -> Option<u64> {
    unsafe {
        if crate::proxy::is_proxy(recv) {
            return None;
        }
        let (env, entry) = closure_boxed_entry(recv)?;
        let face = crate::method_value_class::class_accessor_meta(env).is_some()
            || crate::method_value_class::class_method_face_adapter(env).is_some()
            || recv_first_shift(env) != 0;
        (!face).then_some(entry)
    }
}

/// The ordinary call over a borrowed callee the uniform adapter ABI
/// does not reach. The argv is copied out first: the call can run
/// another tail-position site.
unsafe extern "C" fn tail_shim(recv: AnyValue, argv: *const u64, argc: i64) -> AnyValue {
    unsafe {
        let mut buf = [VALUE_UNDEFINED; MAX_BOXED_ARGS];
        let n = (argc.max(0) as usize).min(MAX_BOXED_ARGS);
        for (i, slot) in buf.iter_mut().enumerate().take(n) {
            *slot = *argv.add(i);
        }
        __torajs_any_call(recv, buf.as_ptr(), argc)
    }
}

/// [`tail_shim`] over a callee the site's reference keeps alive,
/// released once the call is over.
unsafe extern "C" fn tail_shim_owned(recv: AnyValue, argv: *const u64, argc: i64) -> AnyValue {
    unsafe {
        let out = tail_shim(recv, argv, argc);
        crate::nanbox_ffi::__torajs_anyv_rc_dec(recv);
        out
    }
}
