//! The code host the prelinked runtime image carries: a wrapper of the
//! dynamic-code entry that hands a source to a compile service when
//! one is installed, and the entries the three function-kind
//! constructors and the Function constructor can be switched to. With
//! the slot empty and nothing armed, every path goes straight to the
//! original entry.

#![no_std]

// a test build compiles every dependency with unwinding panics, which
// core alone cannot provide; std then brings the panic handler
#[cfg(panic = "unwind")]
extern crate std;

use core::ffi::{c_char, c_void};
use core::sync::atomic::{AtomicPtr, Ordering};

/// The compile service, or null when there is none.
#[unsafe(no_mangle)]
pub static __torajs_code_service: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

/// Compiles `n` source parts (string handles, borrowed) of a function of
/// kind `kind`. Returns 0 with the new function's closure value, owned by
/// the caller, at `out`; 1 to refuse; 2 for a syntax error, with a
/// NUL-terminated UTF-8 message in `msg`.
pub type CodeService = unsafe extern "C" fn(
    kind: i64,
    parts: *const *mut c_void,
    n: i64,
    out: *mut u64,
    msg: *mut u8,
    msg_cap: usize,
) -> i64;

pub const KIND_FUNCTION: i64 = 1;
pub const KIND_GENERATOR: i64 = 2;
pub const KIND_ASYNC: i64 = 3;
pub const KIND_ASYNC_GENERATOR: i64 = 4;

/// same value as torajs-anyvalue nanbox.rs `VALUE_UNDEFINED`
const VALUE_UNDEFINED: u64 = 0x0A;
/// same value as torajs-abi closure.rs `FN_ADDR_OFF`
const FN_ADDR_OFF: usize = 8;
/// same value as torajs-abi closure.rs `BOXED_ENTRY_OFF`
const BOXED_ENTRY_OFF: usize = 8 + 24;
/// same value as torajs-abi closure.rs `CAPTURES_OFF`
const CAPTURES_OFF: usize = 8 + 40;

const INLINE_PARTS: usize = 16;
const MSG_CAP: usize = 256;

unsafe extern "C" {
    fn __real___torajs_dynamic_code(kind: i64, argv: *const u64, argc: i64) -> u64;
    fn __real___torajs_fnkind_ctor_name(cell: *const c_void) -> *const u8;
    fn __torajs_anyv_to_str(v: u64) -> *mut c_void;
    fn __torajs_str_drop(s: *mut c_void);
    fn __torajs_throw_check() -> i64;
    fn __torajs_throw_syntax_error(msg: *const c_char);
    fn __torajs_throw_eval_error(msg: *const c_char);
    fn __torajs_malloc(size: usize) -> *mut c_void;
    fn __torajs_free(ptr: *mut c_void, size: usize);
    fn __torajs_genfn_ctor_impl(kind: i64) -> u64;
    fn __torajs_asyncfn_ctor_impl() -> u64;
    fn __torajs_builtin_ctor_value(proto_tag: i64) -> u64;
}

unsafe fn drop_parts(parts: *mut *mut c_void, n: usize) {
    for i in 0..n {
        unsafe { __torajs_str_drop(*parts.add(i)) };
    }
}

unsafe fn serve(kind: i64, argv: *const u64, argc: i64) -> u64 {
    let f = __torajs_code_service.load(Ordering::Relaxed);
    let f: CodeService = unsafe { core::mem::transmute(f) };
    let n = argc.max(0) as usize;
    let mut inline = [core::ptr::null_mut::<c_void>(); INLINE_PARTS];
    let bytes = n * core::mem::size_of::<*mut c_void>();
    let parts: *mut *mut c_void = if n > INLINE_PARTS {
        unsafe { __torajs_malloc(bytes) }.cast()
    } else {
        inline.as_mut_ptr()
    };
    let release = |taken: usize| unsafe {
        drop_parts(parts, taken);
        if n > INLINE_PARTS {
            __torajs_free(parts.cast(), bytes);
        }
    };
    for i in 0..n {
        unsafe {
            *parts.add(i) = __torajs_anyv_to_str(*argv.add(i));
            if __torajs_throw_check() != 0 {
                release(i + 1);
                return VALUE_UNDEFINED;
            }
        }
    }
    let mut out = VALUE_UNDEFINED;
    let mut msg = [0u8; MSG_CAP];
    let rc = unsafe { f(kind, parts, n as i64, &mut out, msg.as_mut_ptr(), MSG_CAP) };
    release(n);
    match rc {
        0 => out,
        2 => {
            unsafe { __torajs_throw_syntax_error(msg.as_ptr().cast()) };
            VALUE_UNDEFINED
        }
        _ => {
            unsafe {
                __torajs_throw_eval_error(c"code generation from strings is not available".as_ptr())
            };
            VALUE_UNDEFINED
        }
    }
}

fn armed() -> bool {
    !__torajs_code_service.load(Ordering::Relaxed).is_null()
}

/// # Safety
/// The contract of `__torajs_dynamic_code`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap___torajs_dynamic_code(
    kind: i64,
    argv: *const u64,
    argc: i64,
) -> u64 {
    if !armed() || kind == 0 {
        return unsafe { __real___torajs_dynamic_code(kind, argv, argc) };
    }
    unsafe { serve(kind, argv, argc) }
}

unsafe fn call_kind(kind: i64, argv: *const u64, argc: i64) -> u64 {
    if !armed() {
        return unsafe { __real___torajs_dynamic_code(KIND_FUNCTION, argv, argc) };
    }
    unsafe { serve(kind, argv, argc) }
}

unsafe extern "C" fn call_function(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe { call_kind(KIND_FUNCTION, argv, argc) }
}

unsafe extern "C" fn call_generator(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe { call_kind(KIND_GENERATOR, argv, argc) }
}

unsafe extern "C" fn call_async(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe { call_kind(KIND_ASYNC, argv, argc) }
}

unsafe extern "C" fn call_async_generator(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe { call_kind(KIND_ASYNC_GENERATOR, argv, argc) }
}

unsafe extern "C" fn native_generator() -> u64 {
    unsafe { call_kind(KIND_GENERATOR, core::ptr::null(), 0) };
    0
}

unsafe extern "C" fn native_async() -> u64 {
    unsafe { call_kind(KIND_ASYNC, core::ptr::null(), 0) };
    0
}

unsafe extern "C" fn native_async_generator() -> u64 {
    unsafe { call_kind(KIND_ASYNC_GENERATOR, core::ptr::null(), 0) };
    0
}

unsafe fn rearm(cell: u64, native: unsafe extern "C" fn() -> u64, call: usize) {
    let cell = cell as *mut u8;
    unsafe {
        *(cell.add(FN_ADDR_OFF) as *mut u64) = native as *const () as u64;
        *(cell.add(BOXED_ENTRY_OFF) as *mut u64) = call as u64;
    }
}

/// Switch the three function-kind constructors' cells, and the
/// Function constructor's call word, to this crate's entries.
/// Re-entrant: a second call writes the same values.
///
/// # Safety
/// The runtime is initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_codehost_arm() {
    unsafe {
        rearm(
            __torajs_genfn_ctor_impl(0),
            native_generator,
            call_generator as *const () as usize,
        );
        rearm(
            __torajs_genfn_ctor_impl(1),
            native_async_generator,
            call_async_generator as *const () as usize,
        );
        rearm(
            __torajs_asyncfn_ctor_impl(),
            native_async,
            call_async as *const () as usize,
        );
        // the Function constructor's call route reaches the entry through an
        // inlined in-crate call, so only its call word is switched
        let f = __torajs_builtin_ctor_value(13) as *mut u8;
        *(f.add(BOXED_ENTRY_OFF) as *mut u64) = call_function as *const () as u64;
    }
}

/// # Safety
/// `cell` is a live closure cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap___torajs_fnkind_ctor_name(cell: *const c_void) -> *const u8 {
    let entry = unsafe { *(cell.cast::<u8>().add(BOXED_ENTRY_OFF) as *const usize) };
    if entry == call_generator as *const () as usize
        || entry == call_async as *const () as usize
        || entry == call_async_generator as *const () as usize
    {
        return unsafe { *(cell.cast::<u8>().add(CAPTURES_OFF) as *const *const u8) };
    }
    unsafe { __real___torajs_fnkind_ctor_name(cell) }
}

#[cfg(not(panic = "unwind"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
