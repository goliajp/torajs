//! Promise<T> substrate for the torajs AOT TypeScript runtime.
//!
//! The entire Promise surface (alloc + pool + drop + resolve/reject +
//! .then/.catch/.finally + .all/.allSettled/.race/.any +
//! queueMicrotask). Microtask queue itself lives in
//! the sibling `torajs-microtask` crate; this crate's resolve/
//! reject/attach paths call into it via `extern "C"`.
//!
//! ## Module split (each ≤ 500 LOC HARD RULE)
//!
//! - [`layout`] — Promise + PromiseCb struct + constants + heap
//!   header + MicrotaskFn typedef. ABI-shared with the ssa_lower-
//!   emitted dispatcher fns + every C-side caller's struct read.
//! - [`pool`] — the cell allocator + 5 alloc variants
//!   (pending/fulfilled/rejected × primitive/heap) + drop +
//!   thenable absorption.
//! - [`state`] — resolve/reject + drain_callbacks + get_value/
//!   get_state. Hot path: drain enqueues each cb onto the
//!   microtask queue.
//! - [`then`] — .then/.catch (simple + closure × 2 handler kinds).
//!   Each variant mints the derived cell and parks the reaction in
//!   it ([`reaction`], one allocation per `then`). Any-param boxing
//!   support in [`then_box`]; the `.finally` pair in [`then_finally`].
//! - [`combinator`] — .all/.allSettled/.race/.any; a pending input
//!   waits in a fan-in, and every reader of a settled value takes it
//!   into its own form through `settled_form`.
//! - [`micro`] — queueMicrotask globals (closure + named-fn
//!   variants). Both pack cb through the queue's i64 arg slot.

// v0.7-A2 step 6b — force-link mmalloc.
extern crate torajs_mmalloc as _;

pub mod closure_abi;
mod combinator;
pub(crate) mod combinator_aggregate;
pub(crate) mod combinator_all_fanin;
pub(crate) mod combinator_all_sync;
pub mod combinator_allsettled;
pub(crate) mod combinator_any;
pub mod combinator_dyn;
pub(crate) mod combinator_fanin_job;
pub(crate) mod combinator_fanin_slot;
pub(crate) mod combinator_iter;
pub(crate) mod combinator_iter_settle;
pub mod combinator_keyed;
pub(crate) mod combinator_patched;
pub(crate) mod combinator_settle;
pub(crate) mod combinator_sparse;
pub(crate) mod combinator_then_override;
pub mod frame;
pub mod layout;
pub mod micro;
pub mod module_await;
pub mod pool;
pub mod print;
pub mod reaction;
pub(crate) mod settled_form;
pub mod state;
pub mod then;
pub mod then_adopt;
pub mod then_box;
pub mod then_finally;
pub mod then_finally_wait;
mod then_twin;
pub mod then_two;
pub mod unhandled;
pub mod unhandled_event;
mod unhandled_report;

pub use combinator::{__torajs_promise_any_sync, __torajs_promise_race_sync};
pub use combinator_all_sync::{__torajs_promise_all_sync, __torajs_promise_all_sync_proved};
pub use combinator_allsettled::__torajs_promise_allsettled_sync;
pub use combinator_dyn::{
    __torajs_promise_all_dyn, __torajs_promise_allsettled_dyn, __torajs_promise_any_dyn,
    __torajs_promise_race_dyn,
};
pub use combinator_keyed::{__torajs_promise_all_keyed_dyn, __torajs_promise_allsettled_keyed_dyn};
pub use micro::{__torajs_queue_microtask_closure, __torajs_queue_microtask_simple};
pub use pool::{
    __torajs_promise_abandon, __torajs_promise_alloc_fulfilled,
    __torajs_promise_alloc_fulfilled_heap, __torajs_promise_alloc_fulfilled_heap_repr,
    __torajs_promise_alloc_fulfilled_repr, __torajs_promise_alloc_pending,
    __torajs_promise_alloc_rejected, __torajs_promise_alloc_rejected_heap, __torajs_promise_drop,
    __torajs_promise_resolve_thenable,
};
pub use state::{
    __torajs_promise_get_state, __torajs_promise_get_value, __torajs_promise_reject,
    __torajs_promise_resolve,
};
pub use then::{
    __torajs_promise_catch_closure, __torajs_promise_catch_simple, __torajs_promise_then_closure,
    __torajs_promise_then_simple,
};
pub use then_adopt::__torajs_promise_adopt_if_thenable;
pub use then_finally::{__torajs_promise_finally, __torajs_promise_finally_closure};
pub use unhandled::{
    __torajs_main_exit_code, __torajs_process_on_unhandled_rejection_register_closure,
    __torajs_process_on_unhandled_rejection_register_simple, __torajs_promise_track_rejection,
};
pub use unhandled_event::{
    __torajs_report_error_mark, __torajs_unhandled_rejection_handled,
    __torajs_unhandled_rejection_hook_closure, __torajs_unhandled_rejection_hook_simple,
};

// Cross-tier extern stubs for cargo unit tests — real symbols
// live in libs (torajs-rc, torajs-throw) + C runtime files at
// `tr build` link time; the microtask queue is the real one (a
// dev-dependency). cargo test doesn't link
// any of those, so panicking stubs keep the test binary linking
// clean. Same pattern as torajs-collections / torajs-weak /
// torajs-cycle test stubs.
/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_rc_inc(_p: *mut core::ffi::c_void) {
    panic!("torajs-promise test stub: rc_inc should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_rc_dec(_p: *mut core::ffi::c_void) -> i32 {
    panic!("torajs-promise test stub: rc_dec should not be called from cargo test");
}

/// The universal drop for the two shapes this crate owns, which the
/// frame tests release through it (as `frame.rs` does); any other
/// shape panics.
///
/// # Safety
/// `p` is NULL, a promise cell or an async frame; the caller gives up
/// one reference.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_value_drop_heap(p: *mut core::ffi::c_void) {
    // the real dispatcher's NaN-box gate: an immediate is no cell
    if p.is_null() || (p as usize) >> 48 != 0 || (p as usize) & 2 != 0 {
        return;
    }
    match unsafe { (*(p as *const layout::HeapHeader)).type_tag } {
        layout::TAG_PROMISE => unsafe { pool::__torajs_promise_drop(p) },
        frame::TAG_ASYNC_FRAME => unsafe { frame::__torajs_frame_drop(p) },
        t => panic!("torajs-promise test stub: value_drop_heap of tag {t}"),
    }
}

/// Calls of the `__torajs_cycle_buffer` stub: only the frame tests
/// make any (a frame parked in a list marks its source as able to
/// close a ring), and they assert how many.
#[cfg(test)]
pub(crate) static CYCLE_BUFFER_CALLS: core::sync::atomic::AtomicUsize =
    core::sync::atomic::AtomicUsize::new(0);

/// Counts the offer; the collector is not linked.
///
/// # Safety
/// Accepts any pointer.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_cycle_buffer(_p: *mut core::ffi::c_void) {
    CYCLE_BUFFER_CALLS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_cycle_unbuffer(_p: *mut core::ffi::c_void) {
    panic!("torajs-promise test stub: cycle_unbuffer should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_set(_tag: i64, _value: i64) {
    panic!("torajs-promise test stub: throw_set should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_type_error(_msg: *const core::ffi::c_char) {
    panic!("torajs-promise test stub: throw_type_error should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_range_error(_msg: *const u8) {
    panic!("torajs-promise test stub: throw_range_error should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_is_undef_cell(_p: *const u8) -> i64 {
    panic!("torajs-promise test stub: is_undef_cell should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_promise_settle_thenable(
    _result: *mut core::ffi::c_void,
    _repr: i64,
    _value: i64,
) -> i64 {
    panic!(
        "torajs-promise test stub: anyv_promise_settle_thenable should not be called from cargo test"
    );
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_box_from_pair(_tag: i64, _value: i64) -> u64 {
    panic!("torajs-promise test stub: anyv_box_from_pair should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_unbox_tag(_v: u64) -> i64 {
    panic!("torajs-promise test stub: anyv_unbox_tag should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_unbox_value(_v: u64) -> i64 {
    panic!("torajs-promise test stub: anyv_unbox_value should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_dynobj_alloc() -> *mut core::ffi::c_void {
    panic!("torajs-promise test stub: dynobj_alloc should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_dynobj_set(
    _obj_slot: *mut *mut core::ffi::c_void,
    _key: *mut core::ffi::c_void,
    _tag: u64,
    _value: u64,
) {
    panic!("torajs-promise test stub: dynobj_set should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_dynobj_set_fresh(
    _obj_slot: *mut *mut core::ffi::c_void,
    _key: *mut core::ffi::c_void,
    _tag: u64,
    _value: u64,
) {
    panic!("torajs-promise test stub: dynobj_set_fresh should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_drop(_s: *mut core::ffi::c_void) {
    panic!("torajs-promise test stub: str_drop should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_box_str_slot(_s: *mut core::ffi::c_void) -> u64 {
    panic!("torajs-promise test stub: anyv_box_str_slot should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_alloc(_cap: u64) -> *mut core::ffi::c_void {
    panic!("torajs-promise test stub: arr_alloc should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_push(
    _arr: *mut core::ffi::c_void,
    _val: i64,
) -> *mut core::ffi::c_void {
    panic!("torajs-promise test stub: arr_push should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_alloc_pooled(_len: u64) -> *mut u8 {
    panic!("torajs-promise test stub: str_alloc_pooled should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_syscall_write(_fd: i32, _buf: *const u8, _n: usize) -> isize {
    panic!("torajs-promise test stub: syscall_write should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_print_err(_s: *const u8) {
    panic!("torajs-promise test stub: str_print_err should not be called from cargo test");
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_write_err(_s: *const u8) {
    panic!("torajs-promise test stub: str_write_err should not be called from cargo test");
}
