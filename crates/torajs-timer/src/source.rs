//! The timers and the immediates as the host loop's timer source
//! (torajs-microtask `host`, kind slot 3): `run_ready` runs the next
//! immediate or due timer of the loop's turn ([`crate::tick`]),
//! `alive` holds the process open while a referenced one is armed or
//! queued, and `arm` bounds the loop's one wait by the time to the
//! next expiry, or makes it a poll when an immediate is queued. Neither
//! waits on a descriptor, so `dispatch` has nothing to read.

use core::ffi::c_void;
use std::sync::atomic::{AtomicPtr, AtomicU64, AtomicUsize, Ordering};

use crate::cell::{ARMED, CLEARED, DONE, FIRED, REFRESHED, RUNNING, Timeout};
pub(crate) use crate::clock::now_ms;
use crate::heap::Heap;
use crate::immediate::Queue;
use crate::tick::{Phase, Step, Turn};

unsafe extern "C" {
    #[link_name = "__torajs_libc_free"]
    fn free(p: *mut c_void);
    fn __torajs_anyv_rc_dec(v: u64);
    fn __torajs_value_drop_heap(p: *mut c_void);
    fn __torajs_any_call_with_this(recv: u64, this_arg: u64, argv: *const u64, argc: i64) -> u64;
    fn __torajs_throw_check() -> i64;
    /// torajs-microtask — install `src` in the slot of `kind`
    fn __torajs_host_source_install(kind: u32, src: *const HostSource);
    /// torajs-microtask — whether some installed source is alive
    fn __torajs_host_alive() -> i32;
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

/// How many armed timers and queued immediates are referenced: the
/// process stays open while this is not 0.
static REFED_ARMED: AtomicUsize = AtomicUsize::new(0);

/// The timer whose callback is running, or null.
static RUNNING_TIMER: AtomicPtr<Timeout> = AtomicPtr::new(core::ptr::null_mut());

/// Put the timers in the host loop, on the first timer the program
/// sets: the method arm is the last thing installed, so once it is in
/// place everything is.
pub(crate) fn install() {
    if crate::methods::installed() {
        return;
    }
    install_all();
}

#[cold]
fn install_all() {
    unsafe { __torajs_host_source_install(KIND_TIMER, &TIMER_SOURCE) };
    crate::methods::install();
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

/// Queue the immediate `t`; the queue takes over the reference the
/// caller holds.
///
/// # Safety
/// `t` is a live immediate that is not queued.
pub(crate) unsafe fn queue(t: *mut Timeout) {
    unsafe {
        (*t).state = ARMED;
        if (*t).refed() {
            REFED_ARMED.fetch_add(1, Ordering::Relaxed);
        }
    }
    let mut q = Queue::take();
    q.push_back(t);
    q.put_back();
}

/// Clear the queued immediate `t`: it drops what it owns now, and the
/// queue its reference when `t` comes to the front.
///
/// # Safety
/// `t` is a queued immediate.
pub(crate) unsafe fn unqueue(t: *mut Timeout) {
    unsafe {
        if (*t).refed() {
            REFED_ARMED.fetch_sub(1, Ordering::Relaxed);
        }
        release_owned(t, DONE);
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
        release_owned(t, state);
        __torajs_value_drop_heap(t as *mut c_void);
    }
}

/// Drop what `t` owns, leaving it in `state`; its references stay.
///
/// # Safety
/// `t`'s owned fields are still set.
unsafe fn release_owned(t: *mut Timeout, state: u16) {
    unsafe {
        crate::ids::on_release(t);
        (*t).state = state;
        let cb = core::mem::replace(&mut (*t).callback, 0);
        __torajs_anyv_rc_dec(cb);
        // the count says where the arguments are: a lone one's bits can
        // be 0 (+0.0)
        let args = core::mem::replace(&mut (*t).args, 0);
        match (*t).argc {
            0 => {}
            1 => __torajs_anyv_rc_dec(args),
            n => {
                let block = args as *mut u64;
                for i in 0..n as usize {
                    __torajs_anyv_rc_dec(block.add(i).read());
                }
                free(block as *mut c_void);
            }
        }
        (*t).argc = 0;
    }
}

/// Run the next job of the loop's turn: 1 one ran, 0 the turn is over
/// (or the loop is not alive, and none begins), -1 its callback threw
/// (the pending throw is the loop's to report).
unsafe extern "C" fn run_ready() -> i32 {
    loop {
        let mut turn = Turn::take();
        if turn.phase == Phase::Idle && unsafe { __torajs_host_alive() } == 0 {
            return 0;
        }
        let q = Queue::take();
        let queued = q.len();
        q.put_back();
        let h = Heap::take();
        let earliest = h.peek().map(|t| unsafe { (*t).when });
        h.put_back();
        let step = turn.next(queued, earliest, now_ms);
        turn.put_back();
        match step {
            Step::End => return 0,
            Step::Timer => return unsafe { run_timer() },
            Step::Immediate => {
                let mut q = Queue::take();
                let t = q.pop_front().expect("an immediate of this turn");
                q.put_back();
                if unsafe { (*t).state } == ARMED {
                    return unsafe { run_immediate(t) };
                }
                // cleared while queued: only the queue's reference is left
                unsafe { __torajs_value_drop_heap(t as *mut c_void) };
            }
        }
    }
}

/// Run `t`'s callback with `t` as `this`: whether it threw.
///
/// # Safety
/// `t` is running and owns its callback.
unsafe fn call(t: *mut Timeout) -> bool {
    unsafe {
        // a lone argument is read in place: the cell owns it until the
        // callback has returned
        let argv = if (*t).argc <= 1 {
            &raw const (*t).args
        } else {
            (*t).args as *const u64
        };
        let r = __torajs_any_call_with_this((*t).callback, t as u64, argv, (*t).argc as i64);
        __torajs_anyv_rc_dec(r);
        __torajs_throw_check() != 0
    }
}

/// Run the earliest timer, which is due. An interval re-arms from the
/// time it ran, as node's does, unless its callback cleared it or
/// threw; a timer its callback refreshed re-arms at the time the
/// refresh set.
unsafe fn run_timer() -> i32 {
    let h = Heap::take();
    let t = h.peek().expect("a due timer");
    h.put_back();
    unsafe {
        disarm(t);
        (*t).state = RUNNING;
        RUNNING_TIMER.store(t, Ordering::Relaxed);
        // only an interval re-arms from the time it ran
        let ran = if (*t).repeats() { now_ms() } else { 0 };
        let threw = call(t);
        RUNNING_TIMER.store(core::ptr::null_mut(), Ordering::Relaxed);
        match (*t).state {
            REFRESHED if !threw => arm(t, (*t).when),
            RUNNING if (*t).repeats() && !threw => arm(t, ran + (*t).delay),
            CLEARED => release(t, DONE),
            _ => {
                debug_assert!(matches!((*t).state, RUNNING | REFRESHED));
                release(t, FIRED);
            }
        }
        if threw { -1 } else { 1 }
    }
}

/// Run the immediate `t`, just taken off the queue with its reference.
///
/// # Safety
/// `t` was queued and not cleared.
unsafe fn run_immediate(t: *mut Timeout) -> i32 {
    unsafe {
        if (*t).refed() {
            REFED_ARMED.fetch_sub(1, Ordering::Relaxed);
        }
        (*t).state = RUNNING;
        let threw = call(t);
        let state = if (*t).state == CLEARED { DONE } else { FIRED };
        release(t, state);
        if threw { -1 } else { 1 }
    }
}

unsafe extern "C" fn alive() -> i32 {
    i32::from(REFED_ARMED.load(Ordering::Relaxed) != 0)
}

/// The milliseconds until the earliest expiry, 0 while an immediate is
/// queued (no descriptor to add).
unsafe extern "C" fn arm_wait(_: *mut c_void) -> i32 {
    let q = Queue::take();
    let queued = q.len();
    q.put_back();
    if queued != 0 {
        return 0;
    }
    let h = Heap::take();
    let next = h.peek().map(|t| unsafe { (*t).when });
    h.put_back();
    match next {
        Some(when) => when.saturating_sub(now_ms()).min(i32::MAX as u64) as i32,
        None => -1,
    }
}

unsafe extern "C" fn dispatch(_: *const c_void) {}
