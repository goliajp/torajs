//! The libc allocator names on the static Linux target, where no libc
//! is linked: std's `System` allocator and the runtime crates that
//! declare `malloc` / `free` in libc shape reach them, and the Layer 2
//! shims in [`crate::extern_api`] answer them, the size of each block
//! kept in front of it so `free` needs none. The Mach-O build links
//! libSystem, whose allocator these names resolve to there.

use core::ffi::c_void;

use crate::extern_api::{
    __torajs_libc_calloc, __torajs_libc_free, __torajs_libc_malloc, __torajs_libc_realloc,
};

/// # Safety
/// Always sound to call; `unsafe` only because it is `extern "C"`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn malloc(size: usize) -> *mut c_void {
    unsafe { __torajs_libc_malloc(size) }
}

/// # Safety
/// `ptr` is null or came from [`malloc`], [`calloc`] or [`realloc`]
/// and is not already freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn free(ptr: *mut c_void) {
    unsafe { __torajs_libc_free(ptr) }
}

/// # Safety
/// Always sound to call; `unsafe` only because it is `extern "C"`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn calloc(nmemb: usize, size: usize) -> *mut c_void {
    unsafe { __torajs_libc_calloc(nmemb, size) }
}

/// # Safety
/// As [`free`] for `ptr`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void {
    unsafe { __torajs_libc_realloc(ptr, size) }
}
