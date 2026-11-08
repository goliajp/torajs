//! libSystem symbols looked up by name when the loader needs them.
//!
//! dyld resolves every symbol tr's own link binds at the launch of
//! every tr process, `tr build` and `tr --version` included, and each
//! one costs it a search of libSystem's re-exported libraries (tens of
//! thousands of instructions). The image's libSystem imports and the
//! calls only the loader makes are needed by an in-process run alone,
//! so they are looked up here, through libSystem's own handle (the
//! search a bind makes, not one of every loaded image).

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::atomic::{AtomicPtr, Ordering::Relaxed};

use crate::sys;

const LIBSYSTEM: &CStr = c"/usr/lib/libSystem.B.dylib";
const RTLD_LAZY: c_int = 0x1;
const RTLD_NOLOAD: c_int = 0x10;

static HANDLE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

type DlOpen = unsafe extern "C" fn(*const c_char, c_int) -> *mut c_void;

/// libSystem's handle. `dlopen` itself comes from the default search
/// once, so tr's link does not bind it either.
fn handle() -> *mut c_void {
    let h = HANDLE.load(Relaxed);
    if !h.is_null() {
        return h;
    }
    // SAFETY: the name is a NUL-terminated literal
    let open = unsafe { sys::dlsym(sys::RTLD_DEFAULT, c"dlopen".as_ptr()) };
    if open.is_null() {
        missing(c"dlopen");
    }
    // SAFETY: libSystem's `dlopen` has this C signature
    let open: DlOpen = unsafe { std::mem::transmute(open) };
    // SAFETY: the path is a NUL-terminated literal; libSystem is loaded in every
    // process, so RTLD_NOLOAD only hands back its handle
    let h = unsafe { open(LIBSYSTEM.as_ptr(), RTLD_LAZY | RTLD_NOLOAD) };
    if h.is_null() {
        missing(LIBSYSTEM);
    }
    HANDLE.store(h, Relaxed);
    h
}

/// The address of libSystem's `name` (C spelling), if libSystem has it.
pub fn lookup(name: &CStr) -> Option<*mut c_void> {
    // SAFETY: `handle` is libSystem's dlopen handle and `name` is NUL-terminated
    let p = unsafe { sys::dlsym(handle(), name.as_ptr()) };
    (!p.is_null()).then_some(p)
}

/// The address of the libSystem import `name` (Mach-O spelling, `_`
/// prefixed), if libSystem has it.
pub fn lookup_import(name: &str) -> Option<*mut c_void> {
    let c_name = CString::new(name.strip_prefix('_')?).ok()?;
    lookup(&c_name)
}

/// A libSystem function looked up on the first call that needs it.
pub(crate) struct ColdFn {
    name: &'static CStr,
    addr: AtomicPtr<c_void>,
}

impl ColdFn {
    pub(crate) const fn new(name: &'static CStr) -> ColdFn {
        ColdFn {
            name,
            addr: AtomicPtr::new(std::ptr::null_mut()),
        }
    }

    /// The function's address; a libSystem without it ends the
    /// process, as a missing bind ends it at launch.
    pub(crate) fn get(&self) -> *mut c_void {
        let p = self.addr.load(Relaxed);
        if !p.is_null() {
            return p;
        }
        let p = lookup(self.name).unwrap_or_else(|| missing(self.name));
        self.addr.store(p, Relaxed);
        p
    }
}

fn missing(name: &CStr) -> ! {
    eprintln!(
        "tr run: libSystem lookup of {} failed",
        name.to_string_lossy()
    );
    std::process::abort()
}
