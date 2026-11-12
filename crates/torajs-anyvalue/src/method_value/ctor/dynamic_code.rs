//! HostEnsureCanCompileStrings (§19.2.1.2) — the one point every
//! runtime route to dynamic code reaches: `eval` called through a value
//! (§19.2.1.1 PerformEval), the Function constructor called or
//! constructed through its cell, and the generator / async / async
//! generator function constructors (§20.2.1.1.1 CreateDynamicFunction).
//! A program carries no compiler to run a source string with, so the
//! host refuses to compile one, raising an EvalError; every step the
//! spec orders ahead of that refusal still runs first.

use core::ffi::{c_char, c_void};

use crate::nanbox::VALUE_UNDEFINED;

unsafe extern "C" {
    fn __torajs_throw_check() -> i64;
    /// torajs-throw — records a pending EvalError.
    fn __torajs_throw_eval_error(msg: *const c_char);
    fn __torajs_str_drop(s: *mut c_void);
}

/// `kind`: §19.2.1.1 PerformEval.
pub const KIND_EVAL: i64 = 0;
/// `kind`: §20.2.1.1.1 CreateDynamicFunction, for any of the four
/// function kinds; the kind changes nothing before the refusal.
pub const KIND_FUNCTION: i64 = 1;

/// Run the steps ahead of HostEnsureCanCompileStrings for `kind` over
/// the call's arguments (`argv[..argc]`, borrowed), then refuse.
///
/// For eval, no argument answers undefined and a non-String argument
/// answers itself (§19.2.1.1 step 2), owned like every boxed-entry
/// result. For a dynamic function, every argument passes through
/// ToString left to right — the parameters, then the body (steps 8–10)
/// — and the first one that throws ends the call with that error.
///
/// # Safety
///
/// `argv` points at `argc` live NaN-boxed values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_dynamic_code(kind: i64, argv: *const u64, argc: i64) -> u64 {
    if kind == KIND_EVAL {
        let x = unsafe { super::super::ns_static_util::arg_at(argv, argc, 0) };
        if !crate::locale_list::is_string(x) {
            return unsafe { super::super::ns_static_util::own(x) };
        }
    } else {
        for i in 0..argc.max(0) as usize {
            unsafe {
                let s = crate::nanbox_ffi::__torajs_anyv_to_str(argv.add(i).read());
                __torajs_str_drop(s);
                if __torajs_throw_check() != 0 {
                    return VALUE_UNDEFINED;
                }
            }
        }
    }
    unsafe { __torajs_throw_eval_error(c"code generation from strings is not available".as_ptr()) };
    VALUE_UNDEFINED
}
