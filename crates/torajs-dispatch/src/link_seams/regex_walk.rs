//! Default resolutions of the two roads a guarded replace walk takes
//! only after a `compile`: forward to torajs-regex.

use core::ffi::c_void;

unsafe extern "C" {
    fn __torajs_regex_walk_parked_impl(cell: *mut c_void, generation: u32) -> *mut c_void;
    fn __torajs_regex_walk_release_parked_impl(cell: *mut c_void);
}

/// Default resolution of the lookup of the body a walk began with,
/// once the cell's generation moved (torajs-regex). Only Annex B
/// `compile` moves a generation, so `tr build` stubs it with the trap
/// pad (fam 68) in a program in which `__torajs_regex_compile_inplace`
/// is not live.
///
/// # Safety
/// `cell` is a live `*RegExp` a `compile` moved past `generation`
/// while a walk that began there was registered.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_regex_walk_parked(
    cell: *mut c_void,
    generation: u32,
) -> *mut c_void {
    unsafe { __torajs_regex_walk_parked_impl(cell, generation) }
}

/// Default resolution of the release of the bodies parked from a cell
/// (torajs-regex). Only `compile` parks a body, so `tr build` traps it
/// on the same guard as the lookup above.
///
/// # Safety
/// `cell` is a live `*RegExp` on which no walk is registered.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_regex_walk_release_parked(cell: *mut c_void) {
    unsafe { __torajs_regex_walk_release_parked_impl(cell) }
}
