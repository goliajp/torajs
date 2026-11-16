//! Integration tests for the capture-box lifecycle. Inline unit
//! tests in `src/lib.rs` cover the happy-path API; these tests
//! exercise invariants that benefit from black-box framing
//! (visibility through the crate's public surface only).

use torajs_capture_box::{
    __torajs_capture_box_alloc_copy, __torajs_capture_box_drop, __torajs_capture_box_inc,
};

// Stand-ins for the runtime providers the release path calls
// (torajs-value-drop, torajs-anyvalue, torajs-cycle), which a test
// binary does not link; a Copy box reaches none of them. The sized
// allocator (torajs-mmalloc) sits over the global one.
#[unsafe(no_mangle)]
extern "C" fn __torajs_value_drop_heap(_p: *mut core::ffi::c_void) {}
#[unsafe(no_mangle)]
extern "C" fn __torajs_anyv_rc_dec(_v: u64) {}
#[unsafe(no_mangle)]
extern "C" fn __torajs_cycle_buffer(_p: *mut core::ffi::c_void) {}
#[unsafe(no_mangle)]
unsafe extern "C" fn __torajs_capture_box_release_held(base: *mut core::ffi::c_void) {
    unsafe { torajs_capture_box::__torajs_capture_box_release_held_impl(base) }
}
#[unsafe(no_mangle)]
extern "C" fn __torajs_malloc(size: usize) -> *mut core::ffi::c_void {
    unsafe { std::alloc::alloc(std::alloc::Layout::from_size_align(size, 8).unwrap()) }.cast()
}
#[unsafe(no_mangle)]
extern "C" fn __torajs_free(p: *mut core::ffi::c_void, size: usize) {
    let layout = std::alloc::Layout::from_size_align(size, 8).unwrap();
    unsafe { std::alloc::dealloc(p.cast(), layout) };
}

/// `inc` is monotonic — N increments leave the box live for N drops.
/// The previous (N-1) drops must NOT free the underlying allocation;
/// the Nth one does. Detecting the free indirectly: after N drops
/// the slot pointer is dangling, but a fresh alloc may (or may not,
/// depending on allocator) reuse the same address. We test the
/// no-crash + no-leak shape: walk through inc/drop pairs in
/// configurations 1..=8 and verify each completes without
/// double-free / use-after-free (which would be caught by miri /
/// asan if enabled).
#[test]
fn inc_then_drop_balanced_n_pairs() {
    for n in 1..=8 {
        let slot = __torajs_capture_box_alloc_copy(0x1234_5678);
        for _ in 0..n {
            unsafe { __torajs_capture_box_inc(slot) };
        }
        // Confirm read-through works at any inc count.
        let v = unsafe { *(slot as *const i64) };
        assert_eq!(v, 0x1234_5678, "value persists across {n} incs");
        for _ in 0..n {
            unsafe { __torajs_capture_box_drop(slot) };
        }
    }
}

/// Multiple boxes don't share state — concurrent allocs from the
/// same thread return distinct slots, and dropping one doesn't
/// disturb the others.
#[test]
fn multiple_boxes_isolated() {
    let a = __torajs_capture_box_alloc_copy(11);
    let b = __torajs_capture_box_alloc_copy(22);
    let c = __torajs_capture_box_alloc_copy(33);

    assert_ne!(a, b);
    assert_ne!(b, c);
    assert_ne!(a, c);

    assert_eq!(unsafe { *(a as *const i64) }, 11);
    assert_eq!(unsafe { *(b as *const i64) }, 22);
    assert_eq!(unsafe { *(c as *const i64) }, 33);

    // Drop b in the middle — a and c must remain readable.
    unsafe { __torajs_capture_box_drop(b) };
    assert_eq!(unsafe { *(a as *const i64) }, 11);
    assert_eq!(unsafe { *(c as *const i64) }, 33);

    unsafe { __torajs_capture_box_drop(a) };
    unsafe { __torajs_capture_box_drop(c) };
}

/// Value-slot alignment invariant — every alloc returns a pointer
/// aligned for `i64` so direct `*mut i64` reads/writes are
/// well-defined.
#[test]
fn value_slot_8_aligned() {
    for init in [
        0,
        1,
        -1,
        i64::MIN,
        i64::MAX,
        0x1234_5678_9abc_def0_u64 as i64,
    ] {
        let slot = __torajs_capture_box_alloc_copy(init);
        let addr = slot as usize;
        assert_eq!(addr % 8, 0, "value-slot must be 8-aligned for init={init}");
        let v = unsafe { *(slot as *const i64) };
        assert_eq!(v, init);
        unsafe { __torajs_capture_box_drop(slot) };
    }
}

/// Null inputs to `inc` / `drop` are no-ops (matches the
/// safety-contract documentation in `lib.rs`).
#[test]
fn null_inputs_no_op() {
    unsafe {
        __torajs_capture_box_inc(core::ptr::null_mut());
        __torajs_capture_box_drop(core::ptr::null_mut());
        // Repeat several times — confirm idempotent + no segfault.
        for _ in 0..16 {
            __torajs_capture_box_inc(core::ptr::null_mut());
            __torajs_capture_box_drop(core::ptr::null_mut());
        }
    }
}

/// A box no closure captured: the declaring frame's stake is the only
/// one, and its drop frees the box.
#[test]
fn drop_without_any_inc_frees_box() {
    for _ in 0..16 {
        let slot = __torajs_capture_box_alloc_copy(0);
        unsafe { __torajs_capture_box_drop(slot) };
    }
    // No assertion past drop — if drop double-freed or leaked, asan
    // / miri / a stress run on this in a loop would catch it.
}
