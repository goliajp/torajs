//! The process's one socket registry, and what the first call that
//! takes it does.

use core::sync::atomic::{AtomicPtr, Ordering};

use crate::registry::Registry;

/// The sockets, made on first use. The JS runtime is single-threaded:
/// a kernel or a host source entry runs alone, and none keeps the reference past
/// its return.
static REGISTRY: AtomicPtr<Registry> = AtomicPtr::new(core::ptr::null_mut());

pub(crate) fn registry() -> &'static mut Registry {
    let mut p = REGISTRY.load(Ordering::Relaxed);
    if p.is_null() {
        p = make();
    }
    // SAFETY: made above and never freed; see REGISTRY
    unsafe { &mut *p }
}

// kept out of line so every caller inlines only the load and the test
#[cold]
#[inline(never)]
fn make() -> *mut Registry {
    // a shell hands a process 256 descriptors on macOS, far fewer than a server holds
    #[cfg(not(target_os = "windows"))]
    torajs_syscall::rlimit::raise_nofile();
    let p = Box::into_raw(Box::default());
    REGISTRY.store(p, Ordering::Relaxed);
    p
}
