//! The sockets as a host wait source (torajs-microtask's net slot):
//! the externs it calls, the module's waiter, and the four answers the
//! host loop asks of it. See the crate docs for the loop.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use crate::{registry, stream_kernels};

#[cfg(not(test))]
unsafe extern "C" {
    pub(crate) fn __torajs_promise_alloc_pending() -> *mut c_void;
    pub(crate) fn __torajs_promise_resolve(p: *mut c_void, value: i64);
    pub(crate) fn __torajs_promise_drop(p: *mut c_void);
    pub(crate) fn __torajs_rc_inc(p: *mut c_void);
    /// torajs-microtask — `kind` 2 is the sockets' slot.
    fn __torajs_host_source_install(kind: u32, src: *const HostSource);
    fn __torajs_wait_set_add(set: *mut c_void, fd: i32, events: i16) -> u32;
    fn __torajs_wait_set_revents(set: *const c_void, slot: u32) -> i16;
    /// torajs-microtask — the process's one completion queue, a
    /// `torajs_ioq::Ioq`.
    pub(crate) fn __torajs_loop_io() -> *mut c_void;
}

#[cfg(test)]
pub(crate) unsafe extern "C" fn __torajs_promise_alloc_pending() -> *mut c_void {
    panic!("torajs-net-rt test stub: __torajs_promise_alloc_pending");
}
#[cfg(test)]
pub(crate) unsafe extern "C" fn __torajs_promise_resolve(_p: *mut c_void, _value: i64) {
    panic!("torajs-net-rt test stub: __torajs_promise_resolve");
}
#[cfg(test)]
pub(crate) unsafe extern "C" fn __torajs_promise_drop(_p: *mut c_void) {
    panic!("torajs-net-rt test stub: __torajs_promise_drop");
}
#[cfg(test)]
pub(crate) unsafe extern "C" fn __torajs_rc_inc(_p: *mut c_void) {
    panic!("torajs-net-rt test stub: __torajs_rc_inc");
}
#[cfg(test)]
unsafe extern "C" fn __torajs_host_source_install(_kind: u32, _src: *const HostSource) {
    panic!("torajs-net-rt test stub: __torajs_host_source_install");
}
#[cfg(test)]
unsafe extern "C" fn __torajs_wait_set_add(_set: *mut c_void, _fd: i32, _events: i16) -> u32 {
    panic!("torajs-net-rt test stub: __torajs_wait_set_add");
}
#[cfg(test)]
unsafe extern "C" fn __torajs_wait_set_revents(_set: *const c_void, _slot: u32) -> i16 {
    panic!("torajs-net-rt test stub: __torajs_wait_set_revents");
}

/// Each test thread's own queue, standing for the loop's.
#[cfg(test)]
pub(crate) unsafe extern "C" fn __torajs_loop_io() -> *mut c_void {
    thread_local! {
        static IO: *mut c_void = Box::into_raw(Box::new(torajs_ioq::Ioq::new())).cast();
    }
    IO.with(|q| *q)
}

/// torajs-microtask's `HostSource` (C layout).
#[repr(C)]
struct HostSource {
    run_ready: unsafe extern "C" fn() -> i32,
    alive: unsafe extern "C" fn() -> i32,
    arm: unsafe extern "C" fn(set: *mut c_void) -> i32,
    dispatch: unsafe extern "C" fn(set: *const c_void),
}

/// The sockets as a host wait source, installed in the net slot.
static NET_SOURCE: HostSource = HostSource {
    run_ready: net_run_ready,
    alive: net_alive,
    arm: net_arm,
    dispatch: net_dispatch,
};

/// The host source kind of the sockets.
const KIND_NET: u32 = 2;

/// The promise the module's loop waits on, one reference ours.
static WAITER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static SOURCE_INSTALLED: AtomicBool = AtomicBool::new(false);

/// The promise [`NET_SOURCE`] fulfils with the number of events ready.
///
/// # Safety
/// The promise and microtask runtimes must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_wait() -> *mut c_void {
    unsafe { install() };
    let mut p = WAITER.load(Ordering::Relaxed);
    if p.is_null() {
        p = unsafe { __torajs_promise_alloc_pending() };
        WAITER.store(p, Ordering::Relaxed);
    }
    // the caller's reference; the first stays ours
    unsafe { __torajs_rc_inc(p) };
    p
}

/// Install [`NET_SOURCE`] in the host loop, once.
///
/// # Safety
/// The microtask runtime must be usable.
pub(crate) unsafe fn install() {
    if !SOURCE_INSTALLED.swap(true, Ordering::Relaxed) {
        unsafe { __torajs_host_source_install(KIND_NET, &NET_SOURCE) };
    }
}

/// Whether the module waits on the kernels' promise.
fn waiting() -> bool {
    !WAITER.load(Ordering::Relaxed).is_null()
}

/// The ready job: hand a request's outcome to its sink, or fulfil the
/// waiting promise once events are queued (1), else none (0). It queues the promise's reactions and runs
/// nothing of the program, so it never throws.
unsafe extern "C" fn net_run_ready() -> i32 {
    let reg = registry();
    let waiter = WAITER.load(Ordering::Relaxed);
    if waiter.is_null() || reg.ready.is_empty() {
        if unsafe { stream_kernels::fulfil(reg) } {
            return 1;
        }
        // a request's sink settles a promise and may send the next
        // request; the registry is not borrowed while it runs
        let Some(job) = reg.completed() else {
            return 0;
        };
        job.run();
        return 1;
    }
    WAITER.store(core::ptr::null_mut(), Ordering::Relaxed);
    let n = reg.ready.len() as f64;
    unsafe {
        __torajs_promise_resolve(waiter, n.to_bits() as i64);
        __torajs_promise_drop(waiter);
    }
    1
}

/// Alive exactly while [`net_arm`] adds a descriptor or a limit: a
/// socket with output to write, or any open socket while the module
/// waits.
unsafe extern "C" fn net_alive() -> i32 {
    i32::from(registry().has_wants(waiting()))
}

/// Add the sockets' descriptors to the wait; a limit only while a
/// listener rests.
unsafe extern "C" fn net_arm(set: *mut c_void) -> i32 {
    registry().arm(waiting(), |fd, events| unsafe {
        __torajs_wait_set_add(set, fd, events)
    })
}

/// Turn the completion queue (what arrived on the connections), then
/// act on what the wait found; whole messages become events, which
/// the next [`net_run_ready`] hands to the module.
unsafe extern "C" fn net_dispatch(set: *const c_void) {
    // no reference to the registry across the turn: its callbacks take one
    crate::registry::queue_turn(0);
    registry().dispatch(|slot| unsafe { __torajs_wait_set_revents(set, slot) });
}
