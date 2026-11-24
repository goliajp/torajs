//! Bacon & Rajan trial-deletion cycle collector for the torajs AOT
//! TypeScript runtime.
//!

//! ## Algorithm
//!
//! Three-color trial deletion from D. F. Bacon & V. T. Rajan,
//! "Concurrent Cycle Collection in Reference Counted Systems"
//! (ECOOP 2001). Same approach Python's `gc` + CPython's cyclic-
//! garbage finder use.
//!
//! - **PURPLE** — buffered as a potential cycle root (rc went down
//!   on a cyclic-shape type but stayed positive).
//! - **GRAY** — being marked during a current trial-deletion pass.
//! - **WHITE** — confirmed garbage; freed by the collect phase.
//! - **BLACK** — in use, no cycle suspicion (default state).
//!
//! ## Module split
//!
//! - [`layout`] — heap header + class-layout struct + color helpers +
//!   classification predicates (`is_class_obj`, `is_visitable_arr`,
//!   `has_walkable_children`).
//! - [`arr`] — Array<T> byte-offset accessors (`arr_len_of`,
//!   `arr_slot_at`, `arr_slot_clear`). Standalone — no `torajs-arr`
//!   dep, mirrors the C source's pattern of independent layout
//!   knowledge in the collector.
//! - [`buffer`] — global candidate buffer + `cycle_buffer` /
//!   `cycle_unbuffer` extern fns. AtomicPtr-static pattern (same as
//!   `torajs-weak::registry` + `torajs-arr::pool`).
//! - `children` — per-shape child enumeration + slot clearing
//!   (`for_each_child` / `clear_child_slot`). The layout half the
//!   three phases keep asking for: every cyclic shape's "where are
//!   my children" lives there, so teaching the walk a new shape is
//!   an arm in that file, not an edit to the algorithm.
//! - [`collect`] — the three phases (`mark_gray` / `scan` /
//!   `repaint` / `collect_white`) + the public `cycle_collect` /
//!   `cycle_at_exit_drain` entry points.
//!
//! ## Cross-tier hooks
//!
//! - `__torajs_value_drop_heap` (from torajs-value-drop at `tr build`
//!   link) — invoked by `collect_white` to drop surviving non-cycle
//!   children with their type-specific dec paths.
//! - `__torajs_class_layouts` / `__torajs_n_class_layouts` (emitted
//!   by torajs-link at `tr build` link time) — the per-class
//!   field-offset metadata that lets the walker descend into
//!   class-instance children. Stub (length 0) at cargo test time.
//!
//! ## Scope (matches the C source)
//!
//! - Class instances (TAG_OBJ with declared class_tag) walk via
//!   `__torajs_class_layouts`.
//! - Arrays (TAG_ARR) walk every slot — slots pointing to class
//!   instances or arrays participate. Array<Any>'s 16B slot stride
//!   isn't decoded yet — only Array<T>'s 8B slots.
//! - Closures leak: their env layout isn't reachable from the
//!   runtime side. Lands as a follow-up.
//! - Manual `gc()` trigger + threshold-driven auto-collect +
//!   main-exit drain. Single-threaded; non-concurrent.

// v0.7-A2 step 6b — force-link mmalloc.
extern crate torajs_mmalloc as _;

pub(crate) mod accessor;
pub mod arr;
pub mod buffer;
pub mod capture_box;
pub(crate) mod cell_free;
pub(crate) mod children;
pub(crate) mod closure_walk;
pub mod collect;
pub(crate) mod defer;
pub mod dynobj;
pub mod finreg;
pub mod frame;
pub(crate) mod iter_src;
pub mod layout;
pub mod layout_bag;
#[cfg(test)]
mod layout_table_stub;
pub mod map;
pub mod obj_drop;
pub(crate) mod promise;
pub mod proxy;
pub(crate) mod view_buffer;
mod walkable;
pub(crate) mod work_stack;

pub use buffer::{__torajs_cycle_buffer, __torajs_cycle_unbuffer};
pub use collect::{__torajs_cycle_at_exit_drain, __torajs_cycle_collect};
pub use obj_drop::__torajs_obj_drop_rc;

// Cross-tier extern stubs for cargo unit tests — `__torajs_value_drop_heap`
// is provided by torajs-value-drop at `tr build` link time; cargo test
// doesn't link that, so a panicking stub keeps the test binary
// linking clean.
/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_value_drop_heap(_p: *mut core::ffi::c_void) {
    panic!(
        "torajs-cycle unit-test stub: __torajs_value_drop_heap should not be called from cargo test paths"
    );
}

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_map_iter_detach(_p: *mut core::ffi::c_void) {
    panic!(
        "torajs-cycle unit-test stub: __torajs_map_iter_detach should not be called from cargo test paths"
    );
}

// L3b #4 — `obj_drop.rs` references torajs-rc's dec + torajs-weak's
// dying hook; neither crate links into the cargo test binary. The
// null-input path never reaches them, so panicking stubs keep the
// linker satisfied and misfires loud.
/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_rc_dec(_p: *mut core::ffi::c_void) -> i32 {
    panic!(
        "torajs-cycle unit-test stub: __torajs_rc_dec should not be called from cargo test paths"
    );
}

/// No weak observer exists in a unit test, so the collector never
/// asks the registry.
#[cfg(test)]
#[unsafe(no_mangle)]
pub static __torajs_weakref_active: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_weakref_target_dying(_target: *mut core::ffi::c_void) {
    panic!(
        "torajs-cycle unit-test stub: __torajs_weakref_target_dying should not be called from cargo test paths"
    );
}

/// A test that buffers cells reaches the collector, whose deferred
/// finalization releases strings; no test gets that far.
/// # Safety
/// Never called; any call panics.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_drop(_s: *mut core::ffi::c_void) {
    panic!(
        "torajs-cycle unit-test stub: __torajs_str_drop should not be called from cargo test paths"
    );
}
