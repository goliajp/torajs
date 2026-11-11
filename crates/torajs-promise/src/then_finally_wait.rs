//! `.finally`'s wait on a promise its handler returned — §27.2.5.3's
//! `promiseResolve(C, r).then(() => value)` over a builtin `then`.

use core::ffi::c_void;

use crate::layout::{STATE_FULFILLED, as_promise};
use crate::pool::__torajs_promise_drop;
use crate::reaction::record::{
    __torajs_promise_attach_then_ops, ReactionOps, TraceVisit, visit_slot,
};
use crate::state::__torajs_promise_reject;
use crate::then_finally::forward_source;

unsafe extern "C" {
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(n: usize) -> *mut c_void;
    #[link_name = "__torajs_libc_free"]
    fn free(p: *mut c_void);
    fn __torajs_rc_inc(p: *mut c_void);
}

/// The waited-on promise settled — §27.2.5.3's `.then(() => value)`.
/// The record hangs on `inner`, so `inner` is its back-pointer
/// (`reaction::record`); `source` and `result` are stakes.
#[repr(C)]
struct FinallyWaitArg {
    source: *mut c_void,
    inner: *mut c_void,
    result: *mut c_void,
}

unsafe extern "C" fn finally_wait_dispatch(arg: i64) {
    let a = arg as *mut FinallyWaitArg;
    unsafe {
        let ip = as_promise((*a).inner);
        if (*ip).state == STATE_FULFILLED {
            forward_source((*a).source, (*a).result);
        } else {
            // The `.then(() => value)` §27.2.5.3 builds has no
            // onRejected, so a rejected wait displaces the source's
            // settlement on either leg.
            //
            // Like the source leg, this one takes a stake: the inner
            // promise is one the handler made and this job is about
            // to drop, so it may be the only owner of its reason.
            let reason = (*ip).value;
            let rp = as_promise((*a).result);
            (*rp).value_repr = (*ip).value_repr;
            (*rp).value_is_heap = (*ip).value_is_heap;
            if (*ip).value_is_heap != 0 && reason != 0 {
                __torajs_rc_inc(reason as *mut c_void);
            }
            __torajs_promise_reject((*a).result, reason);
        }
        __torajs_promise_drop((*a).source);
        __torajs_promise_drop((*a).inner);
        __torajs_promise_drop((*a).result);
        free(a as *mut c_void);
    }
}

/// §27.2.5.3's `promiseResolve(C, r).then(() => value)` over a
/// returned promise that resolve answers as itself and whose builtin
/// `then` constructs with %Promise%: attach the wait directly.
/// Consumes one stake on each of `source`, `inner`, `result` (all
/// three move into the job). The any lane's finally
/// reaction (torajs-anyvalue `then_any_dispatch`) shares it.
///
/// # Safety
/// All three are live promise cells; `source` is settled.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_promise_finally_wait(
    source: *mut c_void,
    inner: *mut c_void,
    result: *mut c_void,
) {
    unsafe {
        let w = malloc(core::mem::size_of::<FinallyWaitArg>()) as *mut FinallyWaitArg;
        (*w).source = source;
        (*w).inner = inner;
        (*w).result = result;
        __torajs_promise_attach_then_ops(inner, finally_wait_dispatch, w as i64, &WAIT_OPS);
        // the queued job takes its own stake on `inner`
        __torajs_promise_drop(inner);
    }
}

static WAIT_OPS: ReactionOps = ReactionOps {
    trace: wait_trace,
    release: wait_release,
};

unsafe extern "C" fn wait_trace(arg: i64, visit: TraceVisit, ctx: *mut c_void) {
    let a = arg as *mut FinallyWaitArg;
    unsafe {
        visit_slot(&raw mut (*a).source, visit, ctx);
        visit_slot(&raw mut (*a).result, visit, ctx);
    }
}

unsafe extern "C" fn wait_release(arg: i64) -> *mut c_void {
    let a = arg as *mut FinallyWaitArg;
    unsafe {
        let result = (*a).result;
        __torajs_promise_drop((*a).source);
        free(a as *mut c_void);
        result
    }
}
