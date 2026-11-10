//! The heap reaction record face of torajs-promise
//! (`reaction::record`) that the any lane's reactions attach through:
//! the block's pointer to its source is a back-pointer while parked
//! and a stake once the job is queued, and the ops tell the drop
//! kernel and the cycle collector what the block owns.

use core::ffi::c_void;

use crate::nanbox::{AnyValue, as_void_ptr, is_cell};

/// The visit callback a trace reports through — the closure trace ABI:
/// `(index, child, slot address, ctx)`.
pub(crate) type TraceVisit = unsafe extern "C" fn(i64, *mut c_void, *mut c_void, *mut c_void);

/// torajs-promise `reaction::record::ReactionOps` (lockstep).
#[repr(C)]
pub(crate) struct ReactionOps {
    pub(crate) trace: unsafe extern "C" fn(i64, TraceVisit, *mut c_void),
    pub(crate) release: unsafe extern "C" fn(i64) -> *mut c_void,
}

unsafe extern "C" {
    pub(crate) fn __torajs_promise_attach_then_ops(
        source: *mut c_void,
        invoke: unsafe extern "C" fn(i64),
        arg: i64,
        ops: *const ReactionOps,
    );
}

/// Report a cell-pointer slot when it holds one.
///
/// # Safety
/// `slot` points at a word of a live block; `visit` / `ctx` are the
/// pair a trace was handed.
pub(crate) unsafe fn visit_ptr(slot: *mut *mut c_void, visit: TraceVisit, ctx: *mut c_void) {
    unsafe {
        if !(*slot).is_null() {
            visit(0, *slot, slot as *mut c_void, ctx);
        }
    }
}

/// Report an `AnyValue` slot when it boxes a cell. The collector clears
/// a slot it breaks to 0, which a release reads as accounted for.
///
/// # Safety
/// As [`visit_ptr`].
pub(crate) unsafe fn visit_box(slot: *mut AnyValue, visit: TraceVisit, ctx: *mut c_void) {
    unsafe {
        let v = *slot;
        if v != 0 && is_cell(v) {
            visit(0, as_void_ptr(v), slot as *mut c_void, ctx);
        }
    }
}
