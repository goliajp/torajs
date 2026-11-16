//! A pending source given up on (`__torajs_promise_abandon`) releases
//! its list as its death would, and stays a live pending promise.

use super::*;
use crate::layout::STATE_FULFILLED;
use crate::pool::__torajs_promise_abandon;
use crate::reaction::candidate::FLAG_LIST_EDGE;
use crate::state::__torajs_promise_get_state;

/// A record whose release reports itself and hands back `held`, the
/// derived cell its block holds a reference on (null: none).
struct Held {
    released: bool,
    held: *mut c_void,
}

unsafe extern "C" fn held_cb(_arg: i64) {
    unreachable!("an abandoned source runs none of its reactions");
}

unsafe extern "C" fn held_trace(_arg: i64, _visit: TraceVisit, _ctx: *mut c_void) {}

unsafe extern "C" fn held_release(arg: i64) -> *mut c_void {
    let h = arg as *mut Held;
    unsafe {
        (*h).released = true;
        (*h).held
    }
}

static HELD_OPS: ReactionOps = ReactionOps {
    trace: held_trace,
    release: held_release,
};

unsafe fn attach_held(src: *mut c_void, h: &mut Held) {
    unsafe { __torajs_promise_attach_then_ops(src, held_cb, h as *mut Held as i64, &HELD_OPS) }
}

/// Every form in the list goes as on the source's death — frames
/// unlinked and dropped, the inline derived cell cut loose with the
/// list's reference, the record freed — while the source keeps its
/// references and its pending state, and nothing runs.
#[test]
fn an_abandoned_source_releases_its_list_and_stays_pending() {
    let _s = serial();
    let before = offers();
    let mut log = Vec::new();
    let mut a = frame(1, &mut log);
    let mut b = frame(2, &mut log);
    let src = unsafe { crate::pool::alloc_pending() };
    let mut h = Held {
        released: false,
        held: ptr::null_mut(),
    };
    unsafe {
        rc_inc_cell(src);
        __torajs_frame_await_promise(raw(&mut a), src);
        attach_held(src, &mut h);
        let d = __torajs_promise_then_simple(src, Some(double), REPR_I64 as i64);
        rc_inc_cell(src);
        __torajs_frame_await_promise(raw(&mut b), src);
        assert_eq!(rc(src), 1);
        assert_eq!(rc(d), 2, "the caller's and the list's");
        (*as_promise(src)).header.flags |= FLAG_LIST_EDGE;

        __torajs_promise_abandon(src);
        assert!(a.dropped && b.dropped);
        assert!(a.f.next.is_null() && b.f.next.is_null());
        assert!(h.released);
        let dp = as_promise(d);
        assert!((*dp).rx_source.is_null() && (*dp).rx_next.is_null());
        assert_eq!(rc(d), 1, "the list's reference went");
        let sp = as_promise(src);
        assert!((*sp).callbacks.is_null());
        assert_eq!((*sp).header.flags & FLAG_LIST_EDGE, 0, "its tree is empty");
        assert_eq!(rc(src), 1, "the caller's reference stays");
        assert_eq!(__torajs_promise_get_state(src), STATE_PENDING);
        __torajs_microtask_run_until_idle();
        assert!(log.is_empty());
        __torajs_promise_drop(d);
        __torajs_promise_drop(src);
    }
    // the two parks; the abandon offers nothing
    assert_eq!(offers() - before, 2);
}

/// A derived cell only a record's block held dies with the release, and
/// its own list is released in turn.
#[test]
fn a_derived_cell_only_the_record_held_is_freed_with_its_list() {
    let _s = serial();
    let src = unsafe { crate::pool::alloc_pending() };
    let derived = unsafe { crate::pool::alloc_pending() };
    let mut inner = Held {
        released: false,
        held: ptr::null_mut(),
    };
    let mut outer = Held {
        released: false,
        held: derived,
    };
    unsafe {
        attach_held(derived, &mut inner);
        attach_held(src, &mut outer);
        __torajs_promise_abandon(src);
        assert!(outer.released && inner.released);
        assert!((*as_promise(src)).callbacks.is_null());
        __torajs_promise_drop(src);
    }
}

/// A settled promise has nothing that will never run: it is left alone.
#[test]
fn a_settled_promise_is_left_alone() {
    let _s = serial();
    let src = unsafe { crate::pool::alloc_pending() };
    unsafe {
        __torajs_promise_resolve(src, 7);
        __torajs_promise_abandon(src);
        assert_eq!(__torajs_promise_get_state(src), STATE_FULFILLED);
        assert_eq!((*as_promise(src)).value, 7);
        assert_eq!(rc(src), 1);
        __torajs_promise_drop(src);
    }
}
