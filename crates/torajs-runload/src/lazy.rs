//! Imports of a dylib the image may never call (libcurl, for
//! `fetch`): each slot starts at a trampoline that, on its first call,
//! opens the dylib, looks the symbol up, stores it in the slot and
//! jumps there, as dyld's lazy binding does. A program that never calls
//! one never opens the dylib.

use std::ffi::{CString, c_void};
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering::Relaxed};

use crate::sys;

/// Trampolines available; the image binds five libcurl symbols.
pub const MAX_LAZY: usize = 8;
const TRAMPOLINE_SIZE: usize = 8;
const LIBCURL: &std::ffi::CStr = c"/usr/lib/libcurl.4.dylib";

/// Slot address and symbol name (Mach-O spelling) of each trampoline.
static SLOTS: [AtomicUsize; MAX_LAZY] = [const { AtomicUsize::new(0) }; MAX_LAZY];
static NAMES: [AtomicPtr<CString>; MAX_LAZY] =
    [const { AtomicPtr::new(std::ptr::null_mut()) }; MAX_LAZY];
static HANDLE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// Trampoline `k`: `mov x16, #k; b resolve_and_jump`.
#[unsafe(naked)]
unsafe extern "C" fn trampolines() {
    std::arch::naked_asm!(
        ".set k, 0",
        ".rept {n}",
        "mov x16, #k",
        "b {common}",
        ".set k, k + 1",
        ".endr",
        n = const MAX_LAZY,
        common = sym resolve_and_jump,
    );
}

/// Saves the argument registers around [`resolve`], then tail-jumps to
/// the resolved symbol with them restored.
#[unsafe(naked)]
unsafe extern "C" fn resolve_and_jump() {
    std::arch::naked_asm!(
        "stp x29, x30, [sp, #-16]!",
        "mov x29, sp",
        "sub sp, sp, #208",
        "stp x0, x1, [sp, #0]",
        "stp x2, x3, [sp, #16]",
        "stp x4, x5, [sp, #32]",
        "stp x6, x7, [sp, #48]",
        "str x8, [sp, #64]",
        "stp q0, q1, [sp, #80]",
        "stp q2, q3, [sp, #112]",
        "stp q4, q5, [sp, #144]",
        "stp q6, q7, [sp, #176]",
        "mov x0, x16",
        "bl {resolve}",
        "mov x16, x0",
        "ldp x0, x1, [sp, #0]",
        "ldp x2, x3, [sp, #16]",
        "ldp x4, x5, [sp, #32]",
        "ldp x6, x7, [sp, #48]",
        "ldr x8, [sp, #64]",
        "ldp q0, q1, [sp, #80]",
        "ldp q2, q3, [sp, #112]",
        "ldp q4, q5, [sp, #144]",
        "ldp q6, q7, [sp, #176]",
        "mov sp, x29",
        "ldp x29, x30, [sp], #16",
        "br x16",
        resolve = sym resolve,
    );
}

/// Bind trampoline `k`'s symbol into its slot and return the address.
/// A dylib or symbol the system lacks ends the process, as dyld's
/// lazy binder does.
extern "C" fn resolve(k: usize) -> usize {
    let mut handle = HANDLE.load(Relaxed);
    if handle.is_null() {
        // SAFETY: the path is a NUL-terminated literal
        handle = unsafe { sys::dlopen(LIBCURL.as_ptr(), sys::RTLD_NOW | sys::RTLD_GLOBAL) };
        if handle.is_null() {
            missing("dylib", LIBCURL.to_bytes());
        }
        HANDLE.store(handle, Relaxed);
    }
    // SAFETY: only trampoline `k` calls here, and `bind(k, ..)` stored a leaked box
    // in `NAMES[k]` before pointing any slot at it; the box is never freed
    let name = unsafe { &*NAMES[k].load(Relaxed) };
    let c_name = &name.as_bytes_with_nul()[1..];
    // SAFETY: `handle` is libcurl's dlopen handle and `c_name` keeps the trailing NUL
    let addr = unsafe { sys::dlsym(handle, c_name.as_ptr().cast()) } as usize;
    if addr == 0 {
        missing("symbol", name.as_bytes());
    }
    // SAFETY: `bind(k, ..)` stored the slot, which its caller keeps writable for the
    // process's whole life
    unsafe { (SLOTS[k].load(Relaxed) as *mut usize).write(addr) };
    addr
}

fn missing(what: &str, name: &[u8]) -> ! {
    eprintln!(
        "tr run: lazy {what} {} not found",
        String::from_utf8_lossy(name)
    );
    std::process::abort()
}

/// Route the import slot at `slot` (Mach-O name `name`, `_`-prefixed)
/// through trampoline `k`: the slot gets the trampoline's address.
///
/// # Safety
///
/// `slot` is a writable 8-byte slot that lives as long as the process.
pub(crate) unsafe fn bind(k: usize, slot: *mut usize, name: &str) {
    let name = CString::new(name).expect("import names hold no NUL");
    NAMES[k].store(Box::into_raw(Box::new(name)), Relaxed);
    SLOTS[k].store(slot as usize, Relaxed);
    let trampoline = trampolines as *const () as usize + k * TRAMPOLINE_SIZE;
    // SAFETY: the caller hands a writable slot
    unsafe { slot.write(trampoline) };
}

#[cfg(test)]
mod tests {
    use std::ffi::{CStr, c_char};

    // the first call goes through the trampoline and binds the slot;
    // the slot then holds libcurl's own symbol
    #[test]
    fn a_lazy_slot_binds_on_first_call() {
        let slot: *mut usize = Box::into_raw(Box::new(0usize));
        // SAFETY: the leaked box is a writable slot that outlives the test
        unsafe { super::bind(0, slot, "_curl_version") };
        // SAFETY: the same leaked box
        let read = || unsafe { slot.read_volatile() };
        let trampoline = read();
        let call = || {
            // SAFETY: the slot holds the trampoline or `curl_version`, both callable as
            // `curl_version`'s C signature
            let f: extern "C" fn() -> *const c_char = unsafe { std::mem::transmute(read()) };
            // SAFETY: `curl_version` returns a NUL-terminated static string
            unsafe { CStr::from_ptr(f()) }.to_str().unwrap().to_owned()
        };
        let version = call();
        assert!(version.starts_with("libcurl/"), "{version}");
        assert_ne!(read(), trampoline);
        assert_eq!(call(), version);
    }
}
