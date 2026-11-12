//! EvalError (§20.5.5.1), registered and raised beside the shared slot
//! table rather than through it. Only a refusal at
//! HostEnsureCanCompileStrings (§19.2.1.2) raises one, so only a
//! program that can reach dynamic code needs the factory; a slot in
//! the shared table would put its name and its registry word into
//! every program that links the table.

use super::*;
use core::sync::atomic::AtomicPtr;

use crate::registry::NativeErrorFactory;

const NAME: &[u8] = b"EvalError";

/// The program's `__new_EvalError`, or null when it has none.
static FACTORY: AtomicPtr<()> = AtomicPtr::new(ptr::null_mut());

/// Record the program's `__new_EvalError` factory, the way
/// [`crate::__torajs_register_native_error`] records the others.
///
/// # Safety
///
/// `fnptr` is null or a fn-ptr of the [`NativeErrorFactory`] shape.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_register_eval_error(fnptr: *mut c_void) {
    FACTORY.store(fnptr.cast(), Ordering::Relaxed);
}

/// Record a pending EvalError whose `message` is `msg`: an instance
/// built by the registered factory, or, in a program that has none,
/// the bare `EvalError: <msg>` Str the other raisers fall back to. A
/// throw already pending wins, as in every raiser.
///
/// # Safety
///
/// `msg` is a NUL-terminated C string; borrowed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_eval_error(msg: *const c_char) {
    if THROW_ACTIVE.load(Ordering::Relaxed) != 0 {
        return;
    }
    // SAFETY: caller invariant
    let text = unsafe { core::ffi::CStr::from_ptr(msg) }.to_bytes();
    let raw = FACTORY.load(Ordering::Relaxed);
    if raw.is_null() {
        // SAFETY: a fresh Str of exactly the bytes written
        let s = unsafe { mint(&[NAME, b": ", text]) };
        unsafe {
            (*(s as *mut torajs_abi::HeapHeader)).flags |= torajs_abi::str::STR_FLAG_NATIVE_RAISE;
            __torajs_throw_set(ANY_TAG_HEAP, s as i64);
        }
        return;
    }
    // SAFETY: only `__torajs_register_eval_error` stores here, and
    // codegen hands it `__new_EvalError`, a NativeErrorFactory
    let factory = unsafe { core::mem::transmute::<*mut (), NativeErrorFactory>(raw) };
    let err = unsafe { mint(&[text]) };
    // the instance's field store takes its own stake in the message
    let inst = unsafe { factory(err as *mut c_void, crate::registry::ANY_VALUE_UNDEFINED) };
    unsafe {
        __torajs_str_drop(err);
        __torajs_throw_set(ANY_TAG_HEAP, inst as i64);
    }
}

/// A fresh owned Str holding `parts` back to back.
///
/// # Safety
///
/// Calls the torajs-str allocator.
unsafe fn mint(parts: &[&[u8]]) -> *mut u8 {
    let total: usize = parts.iter().map(|p| p.len()).sum();
    let s = unsafe { __torajs_str_alloc_pooled(total as u64) };
    let mut at = STR_HDR_SIZE;
    for p in parts {
        // SAFETY: `at + p.len()` stays within the `total` payload bytes
        unsafe { ptr::copy_nonoverlapping(p.as_ptr(), s.add(at), p.len()) };
        at += p.len();
    }
    s
}
