//! The host's wait sources: the job kinds that live outside the
//! microtask queue (§9.13 FinalizationRegistry cleanup today; child
//! processes, sockets and timers to come), one fixed slot per kind,
//! and the one loop that runs them.
//!
//! A source answers four questions. `run_ready` runs one of its jobs
//! that is ready now (1), says it has none (0), or that the job threw
//! (-1, the pending throw is the caller's). `alive` says whether it
//! may still become ready (the process does not exit while one is).
//! `arm` adds the descriptors it waits on to the [`WaitSet`] without
//! blocking and answers how long it may wait in milliseconds (negative:
//! no limit). `dispatch` reads the descriptors back after the wait and
//! turns what became ready into work: microtasks queued, or jobs its
//! `run_ready` answers next. It runs no user code, so it cannot throw.
//!
//! The loop drains the ticks and the microtasks (`tick`), then asks
//! the sources in kind order for one ready job, and goes back to them
//! after each; when
//! none has one and some source is alive, it arms them all, makes the
//! process's one `poll`, and dispatches in kind order. So a program
//! waits in one place whatever it waits on.
//!
//! The first install points the queue at the loop: until then the exit
//! checkpoint reads one null pointer, and a program that installs no
//! source links none of the loop.

use core::ptr;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};

use super::tick::{TICKS, run_ticks};
use super::{
    __torajs_microtask_run_until_idle, __torajs_uncaught_job_threw, __torajs_uncaught_jobs_install,
};

mod io;
mod stats;
mod wait_set;
pub use io::{__torajs_loop_io, __torajs_loop_io_turn, IoTurn};
pub use wait_set::{__torajs_wait_set_add, __torajs_wait_set_revents, WaitSet};

/// The fixed kind slots, run in this order.
pub const KIND_FINREG: u32 = 0;
pub const KIND_CHILD: u32 = 1;
pub const KIND_NET: u32 = 2;
pub const KIND_TIMER: u32 = 3;
const KINDS: usize = 4;

/// One wait source, in C layout: the crates that install one name it
/// through the C ABI. A source whose `alive` answers non-zero must arm
/// at least one fd or answer a non-negative limit, or the loop waits
/// on nothing forever.
#[repr(C)]
pub struct HostSource {
    pub run_ready: unsafe extern "C" fn() -> i32,
    pub alive: unsafe extern "C" fn() -> i32,
    pub arm: unsafe extern "C" fn(set: *mut WaitSet) -> i32,
    pub dispatch: unsafe extern "C" fn(set: *const WaitSet),
}

static SOURCES: [AtomicPtr<HostSource>; KINDS] = [const { AtomicPtr::new(ptr::null_mut()) }; KINDS];

/// One bit per installed kind.
static INSTALLED: AtomicU32 = AtomicU32::new(0);

/// What one round of `run_ready` over the sources found.
enum Ready {
    Ran,
    Threw,
    None,
}

fn source(kind: usize) -> &'static HostSource {
    // SAFETY: read only for an installed kind; only
    // `__torajs_host_source_install` stores here, a pointer to a source
    // that lives for the program
    unsafe { &*SOURCES[kind].load(Ordering::Relaxed) }
}

fn installed(mask: u32) -> impl Iterator<Item = &'static HostSource> {
    (0..KINDS).filter(move |k| mask & (1 << k) != 0).map(source)
}

/// One ready job, from the first source in kind order that has one.
unsafe fn run_ready(mask: u32) -> Ready {
    for src in installed(mask) {
        match unsafe { (src.run_ready)() } {
            0 => {}
            1 => return Ready::Ran,
            _ => return Ready::Threw,
        }
    }
    Ready::None
}

/// Arm every live source, wait once, dispatch. False when no source
/// is alive: nothing will become ready again, or, for `no_wait`, when
/// some source would have the wait block: only a poll is allowed.
unsafe fn wait_once(mask: u32, no_wait: bool) -> bool {
    let mut armed = 0u32;
    let mut set = WaitSet::take();
    let mut limit = -1i32;
    for kind in 0..KINDS {
        if mask & (1 << kind) == 0 || unsafe { (source(kind).alive)() } == 0 {
            continue;
        }
        armed |= 1 << kind;
        let t = unsafe { (source(kind).arm)(&mut set) };
        if t >= 0 && (limit < 0 || t < limit) {
            limit = t;
        }
    }
    if armed == 0 || (no_wait && limit != 0) {
        set.put_back();
        return false;
    }
    // a zero wait on no descriptor has nothing to learn from the kernel
    if !(limit == 0 && set.len == 0) && set.wait(limit).is_err() {
        // the kernel refused the wait (EINVAL past the descriptor
        // limit, ENOMEM): no source can be served
        wait_failed();
    }
    for src in installed(armed) {
        unsafe { (src.dispatch)(&set) };
    }
    set.put_back();
    true
}

#[cold]
fn wait_failed() -> ! {
    let msg = b"fatal: the event loop's poll failed\n";
    unsafe { torajs_syscall::extern_api::__torajs_syscall_write(2, msg.as_ptr(), msg.len()) };
    torajs_syscall::extern_api::__torajs_syscall_abort()
}

/// The ticks to empty, then the microtasks, until both are empty.
unsafe fn run_jobs() {
    loop {
        unsafe { run_ticks() };
        unsafe { __torajs_microtask_run_until_idle() };
        if TICKS.is_empty() {
            return;
        }
    }
}

/// The exit checkpoint with the loop installed: run the ticks and the
/// microtasks, then one ready host job, and again; wait when only
/// waiting is left; stop when nothing is alive, or at a job that threw,
/// after the jobs ready without waiting (the throw pending again for the
/// end).
unsafe extern "C" fn until_idle() {
    loop {
        unsafe { run_jobs() };
        let mask = INSTALLED.load(Ordering::Relaxed);
        match unsafe { run_ready(mask) } {
            Ready::Ran => continue,
            Ready::Threw => {
                unsafe { __torajs_uncaught_job_threw() };
                return;
            }
            Ready::None => {}
        }
        if !unsafe { wait_once(mask, false) } {
            return;
        }
    }
}

/// [`until_idle`] with no wait: the jobs ready now, for a throw that
/// escaped the top level (the process ends after them). A source that
/// asks for a zero wait between its turns (a queued immediate) still
/// gets its poll.
unsafe extern "C" fn ready_until_idle() {
    loop {
        unsafe { run_jobs() };
        let mask = INSTALLED.load(Ordering::Relaxed);
        match unsafe { run_ready(mask) } {
            Ready::Ran => {}
            Ready::Threw => return,
            Ready::None => {
                if !unsafe { wait_once(mask, true) } {
                    return;
                }
            }
        }
    }
}

/// One step of [`until_idle`], for a module body whose queue ran dry:
/// the ticks first, as a turn to the microtasks.
unsafe extern "C" fn step() -> i32 {
    if !TICKS.is_empty() {
        unsafe { run_ticks() };
        return 1;
    }
    let mask = INSTALLED.load(Ordering::Relaxed);
    match unsafe { run_ready(mask) } {
        Ready::Ran => 1,
        Ready::Threw => -1,
        Ready::None => i32::from(unsafe { wait_once(mask, false) }),
    }
}

/// The loop's three entries, which the queue reaches through
/// [`__torajs_host_loop`] only.
struct HostLoop {
    until_idle: unsafe extern "C" fn(),
    ready_until_idle: unsafe extern "C" fn(),
    step: unsafe extern "C" fn() -> i32,
}

static LOOP: HostLoop = HostLoop {
    until_idle,
    ready_until_idle,
    step,
};

/// Null until the first source is installed, then `&LOOP`. Exported so
/// that the optimizer cannot see `&LOOP` as its only non-null value:
/// knowing it, it calls the loop directly from the checkpoints, and
/// every program that queues a microtask links the whole loop.
#[unsafe(no_mangle)]
static __torajs_host_loop: AtomicPtr<HostLoop> = AtomicPtr::new(ptr::null_mut());

fn host_loop() -> Option<&'static HostLoop> {
    // SAFETY: null or `&LOOP`
    unsafe { __torajs_host_loop.load(Ordering::Relaxed).as_ref() }
}

/// Install `src` in the slot of `kind` (idempotent).
///
/// # Safety
/// `kind` < 4; `src` points to a source that lives for the program.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_host_source_install(kind: u32, src: *const HostSource) {
    SOURCES[kind as usize].store(src as *mut HostSource, Ordering::Relaxed);
    INSTALLED.fetch_or(1 << kind, Ordering::Relaxed);
    install_loop();
}

/// Point the queue's checkpoints at the loop (idempotent).
pub(crate) fn install_loop() {
    __torajs_host_loop.store(&raw const LOOP as *mut HostLoop, Ordering::Relaxed);
    __torajs_uncaught_jobs_install(__torajs_host_jobs_run_ready);
}

/// Whether some installed source is alive: the loop goes on while one
/// is. A source that runs in turns asks before it begins one.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_host_alive() -> i32 {
    let mask = INSTALLED.load(Ordering::Relaxed);
    // SAFETY: `alive` of an installed source runs no user code
    i32::from(installed(mask).any(|src| unsafe { (src.alive)() } != 0))
}

/// The program's exit checkpoint: drain the microtasks, then the host
/// sources until none is alive; with the loop installed, the loop does
/// both (the ticks ahead of the microtasks). Stops at a job that threw.
///
/// # Safety
/// Same as [`__torajs_microtask_run_until_idle`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_host_jobs_run_until_idle() {
    unsafe { checkpoint(|l| l.until_idle) }
}

/// The checkpoint a throw out of the top level runs (torajs-throw's
/// uncaught end): the jobs ready now, with no wait, so a program with
/// a live source still ends.
///
/// # Safety
/// Same as [`__torajs_microtask_run_until_idle`].
pub unsafe extern "C" fn __torajs_host_jobs_run_ready() {
    unsafe { checkpoint(|l| l.ready_until_idle) }
}

/// The loop's entry `pick`; with no loop yet, the microtasks first, as a
/// job there may arm the first timer and so install it.
unsafe fn checkpoint(pick: fn(&HostLoop) -> unsafe extern "C" fn()) {
    if host_loop().is_none() {
        unsafe { __torajs_microtask_run_until_idle() };
    }
    if let Some(l) = host_loop() {
        unsafe { pick(l)() };
    }
}

/// One host job for a module body whose queue ran dry: 1 it ran one,
/// or waited and dispatched; 0 nothing is alive; -1 it threw (the
/// pending throw is the caller's).
///
/// # Safety
/// The caller is the module body (no job is running).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_microtask_host_job() -> i32 {
    match host_loop() {
        Some(l) => unsafe { (l.step)() },
        None => 0,
    }
}

/// Uninstall every source (the tests share the process).
#[cfg(test)]
pub(crate) fn reset_sources() {
    for s in &SOURCES {
        s.store(ptr::null_mut(), Ordering::Relaxed);
    }
    INSTALLED.store(0, Ordering::Relaxed);
    __torajs_host_loop.store(ptr::null_mut(), Ordering::Relaxed);
}
