//! The `Tag::Response` arm of [`crate::__torajs_value_drop_heap`]. The
//! cell's drop lives with the cell in `torajs-fetch`, which installs it
//! here before it hands out the first one, so a program that never
//! fetches links none of it.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering};

/// The drop `torajs-fetch` installs, an `unsafe extern "C"
/// fn(*mut c_void)`; null in a program that never built a cell.
#[unsafe(no_mangle)]
pub static __torajs_response_drop_slot: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

/// Release one reference to the Response cell `p`.
///
/// # Safety
///
/// `p` is a live Response cell.
pub(crate) unsafe fn release(p: *mut c_void) {
    let drop = __torajs_response_drop_slot.load(Ordering::Relaxed);
    // a cell exists only once the drop is installed
    if !drop.is_null() {
        // SAFETY: the slot only ever holds the address of the cell's drop
        let drop =
            unsafe { core::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void)>(drop) };
        unsafe { drop(p) };
    }
}
