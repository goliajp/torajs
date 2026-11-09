//! The per-element job of the `Promise.all` family's fan-in
//! (`combinator_all_fanin`): one reaction per element, holding the
//! shared block, run when the element settles.

use core::ffi::c_void;

use crate::combinator_all_fanin::{AllBlock, MODE_ALL, MODE_ANY};
use crate::layout::{Promise, STATE_FULFILLED, STATE_REJECTED, as_promise};
use crate::pool::__torajs_promise_drop;
use crate::reaction::record::{__torajs_promise_attach_then_ops, ReactionOps, TraceVisit};

unsafe extern "C" {
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(n: usize) -> *mut c_void;
    #[link_name = "__torajs_libc_free"]
    fn free(p: *mut c_void);
    fn __torajs_value_drop_heap(p: *mut c_void);
}

#[repr(C)]
struct AllElemArg {
    block: *mut AllBlock,
    /// The element promise: the record's back-pointer while parked,
    /// a stake once the job is queued (`reaction::record`).
    elem: *mut c_void,
    index: u64,
}

/// Release one job's hold on the block; free it (and anything it still
/// owns) when the last one lets go.
pub(crate) unsafe fn release_block(b: *mut AllBlock) {
    unsafe { __torajs_promise_drop(release_block_handing(b)) }
}

/// [`release_block`], handing the outer promise's stake back (NULL
/// while other jobs still hold the block) rather than dropping it.
unsafe fn release_block_handing(b: *mut AllBlock) -> *mut c_void {
    unsafe {
        (*b).jobs -= 1;
        if (*b).jobs != 0 {
            return core::ptr::null_mut();
        }
        // Non-NULL only when the outer rejected: the array never
        // reached it, so this is where it dies.
        if !(*b).result_arr.is_null() {
            __torajs_value_drop_heap((*b).result_arr);
        }
        let result = (*b).result;
        free(b as *mut c_void);
        result
    }
}

/// The block is shared by every element's record and is no cell, so
/// a record reports nothing (the resolver cells' posture,
/// `combinator_iter_settle`).
static ELEM_OPS: ReactionOps = ReactionOps {
    trace: elem_trace,
    release: elem_release,
};

unsafe extern "C" fn elem_trace(_arg: i64, _visit: TraceVisit, _ctx: *mut c_void) {}

/// The element died with its job parked: it never contributes, so the
/// outer never settles through it.
unsafe extern "C" fn elem_release(arg: i64) -> *mut c_void {
    let a = arg as *mut AllElemArg;
    unsafe {
        let result = release_block_handing((*a).block);
        free(a as *mut c_void);
        result
    }
}

unsafe extern "C" fn all_elem_dispatch(arg: i64) {
    let a = arg as *mut AllElemArg;
    unsafe {
        let b = (*a).block;
        let ep = as_promise((*a).elem);
        if (*b).done == 0 {
            // `any` is the mirror: what short-circuits is a
            // FULFILMENT, and what the counter waits for is the last
            // rejection.
            let short_circuits = if (*b).mode == MODE_ANY {
                (*ep).state == STATE_FULFILLED
            } else {
                (*b).mode == MODE_ALL && (*ep).state == STATE_REJECTED
            };
            if short_circuits {
                crate::combinator_fanin_slot::settle_from(b, ep);
            } else {
                crate::combinator_fanin_slot::store_element(b, (*a).index, ep);
                (*b).remaining -= 1;
                if (*b).remaining == 0 {
                    crate::combinator_fanin_slot::finish(b);
                }
            }
        }
        __torajs_promise_drop((*a).elem);
        release_block(b);
        free(a as *mut c_void);
    }
}

/// One element's job: take a block hold and attach the dispatcher to
/// the borrowed element — settled or not, the attach enqueues at once
/// for a settled source, so one path covers both.
pub(crate) unsafe fn attach_elem(b: *mut AllBlock, pp: *mut Promise, index: u64) {
    unsafe {
        let a = malloc(core::mem::size_of::<AllElemArg>()) as *mut AllElemArg;
        (*a).block = b;
        (*a).elem = pp as *mut c_void;
        (*a).index = index;
        (*b).jobs += 1;
        __torajs_promise_attach_then_ops(pp as *mut c_void, all_elem_dispatch, a as i64, &ELEM_OPS);
    }
}

/// [`attach_elem`] consuming one stake on the element. Shared with the
/// iterator-interleaved lane, whose elements arrive owned, one at a
/// time rather than off an array.
pub(crate) unsafe fn attach_elem_job(b: *mut AllBlock, pp: *mut Promise, index: u64) {
    unsafe {
        attach_elem(b, pp, index);
        __torajs_promise_drop(pp as *mut c_void);
    }
}
