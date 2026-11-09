//! The adoption forward of a `withResolvers` / resolver-function
//! settle with a native promise (§27.2.1.3.2): the thenable job and the
//! reaction that copies the inner promise's settlement onto the target.

use core::ffi::c_void;

use crate::promise_reaction_ops::{
    __torajs_promise_attach_then_ops, ReactionOps, TraceVisit, visit_ptr,
};
use crate::promise_with_resolvers::{
    P_IS_HEAP_OFF, P_REPR_OFF, P_STATE_OFF, P_VALUE_OFF, STATE_REJECTED,
};

unsafe extern "C" {
    fn __torajs_promise_resolve(p: *mut c_void, value: i64);
    fn __torajs_promise_reject(p: *mut c_void, reason: i64);
    fn __torajs_microtask_enqueue(fn_: Option<unsafe extern "C" fn(i64)>, arg: i64);
    fn __torajs_value_drop_heap(p: *mut c_void);
}

/// Forwarding-reaction arg — the inner (adopted) promise and the
/// withResolvers promise the reaction settles. `inner` is a stake
/// across the thenable job and the record's back-pointer once parked
/// (`promise_reaction_ops`); `target` is a stake throughout.
#[repr(C)]
struct ForwardArg {
    inner: *mut c_void,
    target: *mut c_void,
}

/// §27.2.1.3.2 steps 13-15 — resolving `target` with the promise
/// `inner` queues NewPromiseResolveThenableJob, and that job's `then`
/// attaches the forwarding reaction, so `target` settles one job after
/// `inner` would have handed its own reactions the value. Both cells
/// get a stake to survive the delay; the dispatch releases them.
pub(crate) unsafe fn adopt_promise(target: *mut c_void, inner: *mut c_void) {
    unsafe {
        let layout = core::alloc::Layout::from_size_align(16, 8).unwrap();
        let a = std::alloc::alloc(layout) as *mut ForwardArg;
        (*a).inner = inner;
        (*a).target = target;
        torajs_rc::__torajs_rc_inc(inner);
        torajs_rc::__torajs_rc_inc(target);
        __torajs_microtask_enqueue(Some(adopt_forward_job), a as i64);
    }
}

/// The NewPromiseResolveThenableJob of [`adopt_promise`]: `then` on a
/// native promise attaches the forwarding reaction, whose queued job
/// takes its own stake on `inner`, so the one carried to here goes.
unsafe extern "C" fn adopt_forward_job(arg: i64) {
    unsafe {
        let inner = (*(arg as *mut ForwardArg)).inner;
        __torajs_promise_attach_then_ops(inner, adopt_forward_dispatch, arg, &FORWARD_OPS);
        __torajs_value_drop_heap(inner);
    }
}

static FORWARD_OPS: ReactionOps = ReactionOps {
    trace: forward_trace,
    release: forward_release,
};

unsafe extern "C" fn forward_trace(arg: i64, visit: TraceVisit, ctx: *mut c_void) {
    unsafe { visit_ptr(&raw mut (*(arg as *mut ForwardArg)).target, visit, ctx) }
}

/// `inner` died with the reaction parked: `target` never settles
/// through it.
unsafe extern "C" fn forward_release(arg: i64) -> *mut c_void {
    let a = arg as *mut ForwardArg;
    unsafe {
        let target = (*a).target;
        std::alloc::dealloc(
            a as *mut u8,
            core::alloc::Layout::from_size_align(16, 8).unwrap(),
        );
        target
    }
}

/// Reaction body — the inner promise is settled by now (the attach's
/// contract). Copy its storage form onto `target` and settle it, then
/// release both attach stakes. Mirrors the any-lane bridge's
/// `forward_settle` (raw repr/is_heap/value copy + one owner for the
/// droppable value; stamp before settle so drained callbacks read the
/// right repr).
unsafe extern "C" fn adopt_forward_dispatch(arg: i64) {
    unsafe {
        let a = arg as *mut ForwardArg;
        let inner = (*a).inner;
        let target = (*a).target;
        let state = inner.cast::<u8>().add(P_STATE_OFF).read();
        let repr = inner.cast::<u8>().add(P_REPR_OFF).read();
        let is_heap = inner.cast::<u8>().add(P_IS_HEAP_OFF).read();
        let value = (inner.cast::<u8>().add(P_VALUE_OFF) as *const i64).read();
        if is_heap != 0 && value != 0 {
            torajs_rc::__torajs_rc_inc(value as *mut c_void);
        }
        target.cast::<u8>().add(P_REPR_OFF).write(repr);
        target.cast::<u8>().add(P_IS_HEAP_OFF).write(is_heap);
        if state == STATE_REJECTED {
            __torajs_promise_reject(target, value);
        } else {
            __torajs_promise_resolve(target, value);
        }
        __torajs_value_drop_heap(inner);
        __torajs_value_drop_heap(target);
        std::alloc::dealloc(
            a as *mut u8,
            core::alloc::Layout::from_size_align(16, 8).unwrap(),
        );
    }
}
