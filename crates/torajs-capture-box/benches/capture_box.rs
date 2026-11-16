//! Criterion benches for `torajs-capture-box`.
//!
//! The hot path: every closure construction over a captured let
//! triggers `__torajs_capture_box_alloc_copy + N inc`. Bench measures
//! the alloc-inc-drop cycle that represents one "captured-let
//! lifetime"; in practice torajs's closure heavy benchmarks
//! (closure-counter / closure-pipeline-1m) execute this thousands
//! to millions of times per run.

use core::hint::black_box;
use torajs_bench::{Bench, bench_group, bench_main};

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

fn bench_alloc_inc_drop_cycle(c: &mut Bench) {
    c.bench_function("alloc-inc-drop-cycle-100k", |b| {
        b.iter(|| {
            for i in 0..100_000i64 {
                let slot = __torajs_capture_box_alloc_copy(black_box(i));
                unsafe { __torajs_capture_box_inc(black_box(slot)) };
                unsafe { __torajs_capture_box_drop(black_box(slot)) };
                // the second drop releases the declaring frame's stake
                unsafe { __torajs_capture_box_drop(slot) };
            }
        });
    });
}

fn bench_alloc_drop_no_inc(c: &mut Bench) {
    // A box no closure captured: the frame's own drop frees it.
    c.bench_function("alloc-drop-no-inc-100k", |b| {
        b.iter(|| {
            for i in 0..100_000i64 {
                let slot = __torajs_capture_box_alloc_copy(black_box(i));
                unsafe { __torajs_capture_box_drop(black_box(slot)) };
            }
        });
    });
}

bench_group!(benches, bench_alloc_inc_drop_cycle, bench_alloc_drop_no_inc);
bench_main!(benches);
