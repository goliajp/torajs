//! Default resolution of the capture box's release past its Copy test:
//! forwards to torajs-capture-box.

use core::ffi::c_void;

unsafe extern "C" {
    fn __torajs_capture_box_release_held_impl(base: *mut c_void);
}

/// Default resolution of the release of a box that can hold a cell
/// (torajs-capture-box): the payload releases and the collector's
/// buffer. `tr build` stubs it (fam 66) in a program in which no heap
/// or `any` alloc entry and no retype is live, so every box is a Copy
/// box and neither the payload releases nor the collector come along.
///
/// # Safety
/// `base` is the header address of a live capture box that is not a
/// Copy box, its count already decremented.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_capture_box_release_held(base: *mut c_void) {
    unsafe { __torajs_capture_box_release_held_impl(base) }
}
