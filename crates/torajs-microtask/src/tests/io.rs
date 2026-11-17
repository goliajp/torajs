//! `host::io`: the process's one completion queue and the loop's way
//! to turn it.

use crate::host::{__torajs_loop_io, __torajs_loop_io_turn, IoTurn};
use std::sync::atomic::{AtomicI64, Ordering};
use torajs_ioq::Completion;
use torajs_syscall::spawn::{pipe, set_nonblocking};

static GOT: AtomicI64 = AtomicI64::new(i64::MIN);

unsafe extern "C" fn record(_rec: *mut Completion, res: i64, _buf: *const u8) {
    GOT.store(res, Ordering::Relaxed);
}

fn loop_turn() -> IoTurn {
    let p = __torajs_loop_io_turn.load(Ordering::Relaxed);
    assert!(!p.is_null(), "the first queue request fills the turn");
    // SAFETY: only `__torajs_loop_io` stores here, an `IoTurn`
    unsafe { core::mem::transmute::<*mut core::ffi::c_void, IoTurn>(p) }
}

#[test]
fn the_queue_is_made_once_and_the_loop_turns_it() {
    let q = __torajs_loop_io();
    assert_eq!(__torajs_loop_io(), q);
    let turn = loop_turn();
    // nothing registered: a zero wait runs nothing
    assert_eq!(unsafe { turn(0) }, 0);

    let [r, w] = pipe().unwrap();
    set_nonblocking(r).unwrap();
    let rec = Box::into_raw(Box::new(Completion::new(record)));
    unsafe { (*q).recv(rec, r) };
    assert_eq!(unsafe { torajs_syscall::write(w, b"abc") }, Ok(3));
    assert_eq!(unsafe { turn(1000) }, 1);
    assert_eq!(GOT.load(Ordering::Relaxed), 3);
    unsafe {
        assert!((*q).close(rec));
        drop(Box::from_raw(rec));
    }
    torajs_syscall::close(r).unwrap();
    torajs_syscall::close(w).unwrap();
}
