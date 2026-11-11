//! The timers as the host loop's timer source (torajs-microtask
//! `host`, kind slot 3): `run_ready` runs the earliest due timer,
//! `alive` holds the process open while a referenced timer is armed,
//! and `arm` bounds the loop's one wait by the time to the next
//! expiry. Timers wait on no descriptor, so `dispatch` has nothing to
//! read.

use core::ffi::c_void;
use std::sync::atomic::{AtomicPtr, AtomicU64, AtomicUsize, Ordering};

use torajs_syscall::{monotonic_hz, monotonic_ticks};

use crate::cell::{ARMED, CLEARED, DONE, FIRED, REFRESHED, RUNNING, Timeout};
use crate::heap::Heap;

unsafe extern "C" {
    #[link_name = "__torajs_libc_free"]
    fn free(p: *mut c_void);
    fn __torajs_anyv_rc_dec(v: u64);
    fn __torajs_value_drop_heap(p: *mut c_void);
    fn __torajs_any_call_with_this(recv: u64, this_arg: u64, argv: *const u64, argc: i64) -> u64;
    fn __torajs_throw_check() -> i64;
    /// torajs-microtask — install `src` in the slot of `kind`
    fn __torajs_host_source_install(kind: u32, src: *const HostSource);
}

/// torajs-microtask's `HostSource` (C layout).
#[repr(C)]
struct HostSource {
    run_ready: unsafe extern "C" fn() -> i32,
    alive: unsafe extern "C" fn() -> i32,
    arm: unsafe extern "C" fn(set: *mut c_void) -> i32,
    dispatch: unsafe extern "C" fn(set: *const c_void),
}

/// torajs-microtask `KIND_TIMER`.
const KIND_TIMER: u32 = 3;

static TIMER_SOURCE: HostSource = HostSource {
    run_ready,
    alive,
    arm: arm_wait,
    dispatch,
};

/// The arming order the next armed timer takes.
static SEQ: AtomicU64 = AtomicU64::new(0);

/// How many armed timers are referenced: the process stays open while
/// this is not 0.
static REFED_ARMED: AtomicUsize = AtomicUsize::new(0);

/// The timer whose callback is running, or null.
static RUNNING_TIMER: AtomicPtr<Timeout> = AtomicPtr::new(core::ptr::null_mut());

/// Put the timers in the host loop (idempotent).
pub(crate) fn install() {
    unsafe { __torajs_host_source_install(KIND_TIMER, &TIMER_SOURCE) };
    crate::methods::install();
}

/// Milliseconds of the monotonic clock.
pub(crate) fn now_ms() -> u64 {
    (monotonic_ticks() as u128 * 1000 / monotonic_hz() as u128) as u64
}

/// The timer whose callback is running, or null.
pub(crate) fn running() -> *mut Timeout {
    RUNNING_TIMER.load(Ordering::Relaxed)
}

/// Arm `t` to expire at `when`; the heap takes over the reference
/// the caller holds.
///
/// # Safety
/// `t` is a live cell that is not armed.
pub(crate) unsafe fn arm(t: *mut Timeout, when: u64) {
    unsafe {
        (*t).when = when;
        (*t).seq = SEQ.fetch_add(1, Ordering::Relaxed);
        (*t).state = ARMED;
        if (*t).refed() {
            REFED_ARMED.fetch_add(1, Ordering::Relaxed);
        }
        let mut h = Heap::take();
        h.push(t);
        h.put_back();
    }
}

/// Take the armed `t` out of the heap; the caller takes over the
/// heap's reference.
///
/// # Safety
/// `t` is armed.
pub(crate) unsafe fn disarm(t: *mut Timeout) {
    unsafe {
        let mut h = Heap::take();
        h.remove((*t).slot as usize);
        h.put_back();
        if (*t).refed() {
            REFED_ARMED.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// Count `t`, armed, as referenced (`on`) or not, after its flag
/// changed.
pub(crate) fn recount(on: bool) {
    if on {
        REFED_ARMED.fetch_add(1, Ordering::Relaxed);
    } else {
        REFED_ARMED.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Drop what `t` owns and the heap's reference to it, leaving it in
/// `state` (`DONE` cleared, `FIRED` fired).
///
/// # Safety
/// `t` is out of the heap, and its owned fields are still set.
pub(crate) unsafe fn release(t: *mut Timeout, state: u16) {
    unsafe {
        crate::ids::on_release(t);
        (*t).state = state;
        let cb = core::mem::replace(&mut (*t).callback, 0);
        __torajs_anyv_rc_dec(cb);
        let args = core::mem::replace(&mut (*t).args, core::ptr::null_mut());
        if !args.is_null() {
            for i in 0..(*t).argc as usize {
                __torajs_anyv_rc_dec(args.add(i).read());
            }
            free(args as *mut c_void);
        }
        (*t).argc = 0;
        __torajs_value_drop_heap(t as *mut c_void);
    }
}

/// Run the earliest timer if it is due: 1 it ran, 0 none is due, -1
/// its callback threw (the pending throw is the loop's to report).
/// An interval re-arms from the time it ran (`now`), as node's does,
/// unless its callback cleared it or threw; a timer its callback
/// refreshed re-arms at the time the refresh set.
unsafe extern "C" fn run_ready() -> i32 {
    let now = now_ms();
    let t = {
        let h = Heap::take();
        let due = h.peek().filter(|&t| unsafe { (*t).when } <= now);
        h.put_back();
        match due {
            Some(t) => t,
            None => return 0,
        }
    };
    unsafe {
        disarm(t);
        (*t).state = RUNNING;
        RUNNING_TIMER.store(t, Ordering::Relaxed);
        let r = __torajs_any_call_with_this((*t).callback, t as u64, (*t).args, (*t).argc as i64);
        RUNNING_TIMER.store(core::ptr::null_mut(), Ordering::Relaxed);
        __torajs_anyv_rc_dec(r);
        let threw = __torajs_throw_check() != 0;
        match (*t).state {
            REFRESHED if !threw => arm(t, (*t).when),
            RUNNING if (*t).repeats() && !threw => arm(t, now + (*t).delay),
            CLEARED => release(t, DONE),
            _ => {
                debug_assert!(matches!((*t).state, RUNNING | REFRESHED));
                release(t, FIRED);
            }
        }
        if threw { -1 } else { 1 }
    }
}

unsafe extern "C" fn alive() -> i32 {
    i32::from(REFED_ARMED.load(Ordering::Relaxed) != 0)
}

/// The milliseconds until the earliest expiry (no descriptor to add).
unsafe extern "C" fn arm_wait(_: *mut c_void) -> i32 {
    let h = Heap::take();
    let next = h.peek().map(|t| unsafe { (*t).when });
    h.put_back();
    match next {
        Some(when) => when.saturating_sub(now_ms()).min(i32::MAX as u64) as i32,
        None => -1,
    }
}

unsafe extern "C" fn dispatch(_: *const c_void) {}
