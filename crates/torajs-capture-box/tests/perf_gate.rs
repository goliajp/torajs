//! Performance regression gates for `torajs-capture-box`. See [BUDGETS.md].
//!
//! Hot path is the alloc-inc-drop cycle on every closure-captured-let
//! lifetime. BUDGETS.md target: 100k cycles ≤ 5 ms.
//!
//! Run with `cargo test -p torajs-capture-box --test perf_gate --release`.

use std::time::{Duration, Instant};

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

fn time_median<F: FnMut()>(mut op: F, samples: usize) -> Duration {
    let mut times = Vec::with_capacity(samples);
    for _ in 0..samples {
        let start = Instant::now();
        op();
        times.push(start.elapsed());
    }
    times.sort();
    times[samples / 2]
}

#[test]
fn alloc_inc_drop_cycle_100k_under_budget() {
    if !torajs_bench::load_gate().should_measure() {
        return;
    }
    // BUDGETS.md target: 100k cycles ≤ 5 ms (~50 ns/cycle).
    // CI budget: 25 ms (5× headroom).
    let median = time_median(
        || {
            for i in 0..100_000i64 {
                // alloc → rc=1, inc → rc=2, two drops → freed.
                // One-inc / one-drop pair matches closure-construct +
                // env-drop lifecycle for a 1-capture closure.
                let slot = __torajs_capture_box_alloc_copy(i);
                unsafe { __torajs_capture_box_inc(slot) };
                unsafe { __torajs_capture_box_drop(slot) };
                unsafe { __torajs_capture_box_drop(slot) };
            }
        },
        11,
    );
    let budget = Duration::from_millis(25);
    assert!(
        median < budget,
        "alloc_inc_drop_cycle regressed: median {median:?} >= budget {budget:?}"
    );
}

#[test]
fn alloc_drop_no_inc_100k_under_budget() {
    if !torajs_bench::load_gate().should_measure() {
        return;
    }
    // BUDGETS.md target: 100k cycles ≤ 5 ms (alloc + last-stake free).
    // CI budget: 25 ms.
    let median = time_median(
        || {
            for i in 0..100_000i64 {
                let slot = __torajs_capture_box_alloc_copy(i);
                unsafe { __torajs_capture_box_drop(slot) };
            }
        },
        11,
    );
    let budget = Duration::from_millis(25);
    assert!(
        median < budget,
        "alloc_drop_no_inc regressed: median {median:?} >= budget {budget:?}"
    );
}
