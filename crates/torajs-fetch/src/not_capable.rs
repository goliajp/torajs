//! The kernels a `--deny-net` build links in place of
//! `__torajs_fetch_sync`, `__torajs_fetch_abortable`,
//! `__torajs_fetch_response`, `__torajs_fetch_abort` and
//! `__torajs_fetch_body`: the program was built without the `net-out`
//! capability, so `fetch` sends nothing and its promise rejects with a
//! `NotCapable` error.
//!
//! The error is an `Error` instance renamed the way a subclass
//! constructor's `this.name = "NotCapable"` renames one: the program's
//! own `Error` class builds it, and the instance owns `name` and a
//! `stack` whose header line carries that name.

use core::ffi::c_void;

unsafe extern "C" {
    fn __torajs_str_alloc_latin1(src: *const u8, len: i64) -> *mut u8;
    fn __torajs_str_drop(s: *mut u8);
    fn __torajs_make_error(message: *mut c_void) -> *mut c_void;
    fn __torajs_async_rejected(tag: i64, value: i64) -> *mut c_void;
    fn __torajs_frame_result_alloc(repr: i64) -> *mut c_void;
}

macro_rules! message {
    () => {
        "Requires net-out access, which this program was built without (--deny-net)"
    };
}

const NAME: &str = "NotCapable";
const MESSAGE: &str = message!();
/// The `stack` header line, `<name>: <message>`, which is also the
/// whole reason when the program has no `Error` class to build from.
const STACK: &str = concat!("NotCapable: ", message!());

use torajs_abi::error::{NAME_OFF, STACK_OFF};

fn str_of(s: &str) -> *mut u8 {
    unsafe { __torajs_str_alloc_latin1(s.as_ptr(), s.len() as i64) }
}

/// Store the owned Str `s` into the slot at `off` of `err`, releasing
/// what the slot held.
///
/// # Safety
///
/// `err` is a live `Error` instance and `off` one of its Str slots.
unsafe fn replace_slot(err: *mut c_void, off: usize, s: *mut u8) {
    let slot = unsafe { (err as *mut u8).add(off) as *mut *mut u8 };
    let old = unsafe { slot.replace(s) };
    unsafe { __torajs_str_drop(old) };
}

/// The request kernel under `--deny-net`: a promise already rejected with
/// the `NotCapable` error.
///
/// # Safety
///
/// No precondition: no argument is read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fetch_not_capable(
    _url: *mut c_void,
    _method: *mut c_void,
    _headers: *mut c_void,
    _body: *mut c_void,
    _has_body: f64,
) -> *mut c_void {
    let message = str_of(MESSAGE);
    let err = unsafe { __torajs_make_error(message as *mut c_void) };
    // the instance's field took its own reference
    unsafe { __torajs_str_drop(message) };
    let reason = if err.is_null() {
        str_of(STACK)
    } else {
        unsafe {
            replace_slot(err, NAME_OFF, str_of(NAME));
            replace_slot(err, STACK_OFF, str_of(STACK));
        }
        err as *mut u8
    };
    let heap = torajs_abi::AnySlotTag::Heap as i64;
    unsafe { __torajs_async_rejected(heap, reason as i64) }
}

/// The abort kernel under `--deny-net`: no request was sent, so none is
/// aborted.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_fetch_abort_not_capable(_p: *mut c_void) -> f64 {
    0.0
}

/// The body kernel under `--deny-net`: no request was sent, so its
/// body never comes.
///
/// # Safety
///
/// The promise runtime must be usable; `_p` is not read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fetch_body_not_capable(_p: *mut c_void) -> *mut c_void {
    unsafe { __torajs_frame_result_alloc(torajs_abi::promise::REPR_STR as i64) }
}
