//! Heap-record reactions next to parked frames: registration order
//! and a dying source releasing every form alike.

use super::*;

/// A heap-record reaction owning nothing: its job logs `(id, -1)` and
/// lets go of the stake it was queued with on `src`.
pub(super) struct Rec {
    pub(super) id: i64,
    pub(super) log: *mut Vec<(i64, i64)>,
    pub(super) src: *mut c_void,
}

pub(super) unsafe extern "C" fn record_cb(arg: i64) {
    let r = unsafe { &*(arg as *const Rec) };
    unsafe {
        (*r.log).push((r.id, -1));
        crate::pool::__torajs_promise_drop(r.src);
    }
}

unsafe extern "C" fn record_trace(_arg: i64, _visit: TraceVisit, _ctx: *mut c_void) {}

unsafe extern "C" fn record_release(_arg: i64) -> *mut c_void {
    core::ptr::null_mut()
}

static RECORD_OPS: ReactionOps = ReactionOps {
    trace: record_trace,
    release: record_release,
};

/// Park `rec` on its source.
pub(super) unsafe fn attach_record(rec: &Rec) {
    unsafe {
        __torajs_promise_attach_then_ops(rec.src, record_cb, rec as *const Rec as i64, &RECORD_OPS)
    }
}

#[test]
fn frames_and_records_resume_in_registration_order() {
    let _s = serial();
    let before = offers();
    let mut log = Vec::new();
    let mut a = frame(1, &mut log);
    let mut b = frame(2, &mut log);
    let src = pending_source();
    let rec = Rec {
        id: 100,
        log: &mut log,
        src,
    };
    unsafe {
        rc_inc_cell(src);
        __torajs_frame_await_promise(raw(&mut a), src);
        attach_record(&rec);
        __torajs_frame_await_promise(raw(&mut b), src);
        assert_eq!((*as_promise(src)).callbacks, frame_link(&mut b.f));
        __torajs_promise_resolve(src, 5);
        __torajs_microtask_run_until_idle();
        assert_eq!(log, vec![(1, 5), (100, -1), (2, 5)]);
        assert!(a.dropped && b.dropped);
        assert_eq!(rc(src), 1);
        __torajs_promise_drop(src);
    }
    // two parks, two landings, and the record's job letting go of the
    // source it was queued with
    assert_eq!(offers() - before, 5);
}


/// A source dying with every form in its list: each frame is unlinked
/// and dropped, the inline derived cell loses its back-pointer and the
/// list's reference, the record is freed, and nothing runs.
#[test]
fn a_dying_source_releases_frames_inline_cells_and_records_alike() {
    let _s = serial();
    let before = offers();
    let mut log = Vec::new();
    let mut a = frame(1, &mut log);
    let mut b = frame(2, &mut log);
    let src = unsafe { crate::pool::alloc_pending() };
    let rec = Rec {
        id: 100,
        log: &mut log,
        src,
    };
    unsafe {
        rc_inc_cell(src);
        __torajs_frame_await_promise(raw(&mut a), src);
        attach_record(&rec);
        let d = __torajs_promise_then_simple(src, Some(double), REPR_I64 as i64);
        rc_inc_cell(src);
        __torajs_frame_await_promise(raw(&mut b), src);
        assert_eq!(rc(src), 1);
        assert_eq!(rc(d), 2, "the caller's and the list's");

        __torajs_promise_drop(src);
        assert!(a.dropped && b.dropped);
        assert!(a.f.next.is_null() && b.f.next.is_null());
        let dp = as_promise(d);
        assert!((*dp).rx_source.is_null() && (*dp).rx_next.is_null());
        assert_eq!(rc(d), 1, "the list's reference went");
        __torajs_microtask_run_until_idle();
        assert!(log.is_empty());
        __torajs_promise_drop(d);
    }
    // the two parks; the dying source offers nothing
    assert_eq!(offers() - before, 2);
}

