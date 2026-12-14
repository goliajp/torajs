//! `host`: the wait sources and the one loop that runs them.

use super::*;
use crate::host::{
    __torajs_host_alive, __torajs_host_jobs_run_ready, __torajs_host_jobs_run_until_idle,
    __torajs_host_source_install, __torajs_loop_io, __torajs_microtask_host_job, HostSource,
    KIND_CHILD, KIND_FINREG, KIND_NET, KIND_TIMER, reset_sources,
};
use std::sync::atomic::{AtomicI32, AtomicPtr};
use torajs_ioq::{Completion, Done};
use torajs_syscall::spawn::{pipe, set_nonblocking};

static EVENTS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

fn note(e: &'static str) {
    EVENTS.lock().unwrap().push(e);
}

fn events() -> Vec<&'static str> {
    std::mem::take(&mut *EVENTS.lock().unwrap())
}

fn setup() -> std::sync::MutexGuard<'static, ()> {
    let g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_queue();
    reset_sources();
    events();
    g
}

unsafe extern "C" fn job_mt(_: i64) {
    note("microtask");
}

unsafe extern "C" fn job_mt_after_wake(_: i64) {
    note("microtask after wake");
}

unsafe extern "C" fn never() -> i32 {
    0
}

unsafe extern "C" fn limit_none() -> i32 {
    -1
}

/// The finreg shape: `FINREG_LEFT` jobs ready now, each queueing a
/// microtask; `FINREG_THROWS` makes the next one throw.
static FINREG_LEFT: AtomicI32 = AtomicI32::new(0);
static FINREG_THROWS: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn finreg_run() -> i32 {
    if FINREG_LEFT.load(Ordering::Relaxed) == 0 {
        return 0;
    }
    FINREG_LEFT.fetch_sub(1, Ordering::Relaxed);
    note("finreg");
    if FINREG_THROWS.swap(0, Ordering::Relaxed) != 0 {
        return -1;
    }
    unsafe { __torajs_microtask_enqueue(Some(job_mt), 0) };
    1
}

static FINREG: HostSource = HostSource {
    run_ready: finreg_run,
    alive: never,
    limit: limit_none,
    settle: None,
};

#[test]
fn a_finreg_source_alone_runs_its_jobs_between_microtask_drains() {
    let _g = setup();
    FINREG_LEFT.store(2, Ordering::Relaxed);
    unsafe {
        __torajs_host_source_install(KIND_FINREG, &FINREG);
        __torajs_host_source_install(KIND_FINREG, &FINREG);
        __torajs_microtask_enqueue(Some(job_mt), 0);
        __torajs_host_jobs_run_until_idle();
    }
    let want = ["microtask", "finreg", "microtask", "finreg", "microtask"];
    assert_eq!(events(), want);
}

#[test]
fn a_throwing_job_stops_the_checkpoint_and_the_step_answers_it() {
    let _g = setup();
    FINREG_LEFT.store(3, Ordering::Relaxed);
    FINREG_THROWS.store(1, Ordering::Relaxed);
    unsafe {
        __torajs_host_source_install(KIND_FINREG, &FINREG);
        __torajs_host_jobs_run_until_idle();
        assert_eq!(events(), ["finreg"]);
        assert_eq!(__torajs_microtask_host_job(), 1);
        __torajs_microtask_run_until_idle();
        assert_eq!(__torajs_microtask_host_job(), 1);
        assert_eq!(__torajs_microtask_host_job(), 0);
    }
    FINREG_THROWS.store(0, Ordering::Relaxed);
}

#[test]
fn no_source_installed_runs_none() {
    let _g = setup();
    assert_eq!(unsafe { __torajs_microtask_host_job() }, 0);
    unsafe { __torajs_host_jobs_run_until_idle() };
    assert!(events().is_empty());
}

/// A pipe-fed source per waiting kind: alive while `left` > 0; the
/// pipe's read end registered with the loop's completion queue, whose
/// callback, for each byte that arrives, counts `left` down and queues
/// `job_mt_after_wake`.
struct PipeSource {
    left: AtomicI32,
    read_fd: AtomicI32,
    rec: AtomicPtr<Completion>,
    name: &'static str,
}

impl PipeSource {
    const fn new(name: &'static str) -> Self {
        PipeSource {
            left: AtomicI32::new(0),
            read_fd: AtomicI32::new(-1),
            rec: AtomicPtr::new(core::ptr::null_mut()),
            name,
        }
    }

    fn limit(&self) -> i32 {
        note("limit");
        -1
    }

    fn received(&self, res: i64) {
        for _ in 0..res.max(0) {
            note(self.name);
            self.left.fetch_sub(1, Ordering::Relaxed);
            unsafe { __torajs_microtask_enqueue(Some(job_mt_after_wake), 0) };
        }
    }

    /// Alive `n` more times, its read registered with `done`; the
    /// pipe's write end.
    fn open(&self, n: i32, done: Done) -> i32 {
        let [r, w] = pipe().unwrap();
        set_nonblocking(r).unwrap();
        self.read_fd.store(r, Ordering::Relaxed);
        self.left.store(n, Ordering::Relaxed);
        let rec = Box::into_raw(Box::new(Completion::new(done)));
        self.rec.store(rec, Ordering::Relaxed);
        unsafe { (*__torajs_loop_io()).recv(rec, r) };
        w
    }

    /// Take the read out of the queue and close both ends.
    fn close(&self, w: i32) {
        let rec = self.rec.swap(core::ptr::null_mut(), Ordering::Relaxed);
        unsafe {
            (*__torajs_loop_io()).close(rec);
            drop(Box::from_raw(rec));
        }
        torajs_syscall::close(w).unwrap();
        torajs_syscall::close(self.read_fd.load(Ordering::Relaxed)).unwrap();
    }
}

static CHILD: PipeSource = PipeSource::new("child wake");
static NET: PipeSource = PipeSource::new("net wake");

macro_rules! pipe_source {
    ($name:ident, $src:ident, $done:ident) => {
        static $name: HostSource = {
            unsafe extern "C" fn run() -> i32 {
                0
            }
            unsafe extern "C" fn alive() -> i32 {
                ($src.left.load(Ordering::Relaxed) > 0) as i32
            }
            unsafe extern "C" fn limit() -> i32 {
                $src.limit()
            }
            HostSource {
                run_ready: run,
                alive,
                limit,
                settle: None,
            }
        };
        unsafe extern "C" fn $done(_: *mut Completion, res: i64, _: *const u8) {
            $src.received(res)
        }
    };
}

pipe_source!(CHILD_SOURCE, CHILD, child_done);
pipe_source!(NET_SOURCE, NET, net_done);

/// Write `n` bytes, each once the source took the one before, so one
/// callback sees exactly one byte.
fn write_later(src: &'static PipeSource, w: i32, n: i32) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for i in 0..n {
            while src.left.load(Ordering::Relaxed) > n - i {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            assert_eq!(unsafe { torajs_syscall::write(w, b"x") }.unwrap(), 1);
        }
    })
}

#[test]
fn a_waiting_source_is_polled_after_the_ready_jobs_and_wakes_the_queue() {
    let _g = setup();
    FINREG_LEFT.store(1, Ordering::Relaxed);
    let w = CHILD.open(2, child_done);
    let writer = write_later(&CHILD, w, 2);
    unsafe {
        __torajs_host_source_install(KIND_FINREG, &FINREG);
        __torajs_host_source_install(KIND_CHILD, &CHILD_SOURCE);
        __torajs_microtask_enqueue(Some(job_mt), 0);
        // the module body's view: its queue ran dry, one step at a time
        __torajs_microtask_run_until_idle();
        assert_eq!(__torajs_microtask_host_job(), 1);
        __torajs_microtask_run_until_idle();
        assert_eq!(__torajs_microtask_host_job(), 1);
        __torajs_microtask_run_until_idle();
        // the rest of the waits, from the exit checkpoint
        __torajs_host_jobs_run_until_idle();
        assert_eq!(__torajs_microtask_host_job(), 0);
    }
    writer.join().unwrap();
    let want = [
        "microtask",
        "finreg",
        "microtask",
        "limit",
        "child wake",
        "microtask after wake",
        "limit",
        "child wake",
        "microtask after wake",
    ];
    assert_eq!(events(), want);
    CHILD.close(w);
}

/// A timer-kind source ready at once, run after the finreg kind.
static TIMER_LEFT: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn timer_run() -> i32 {
    if TIMER_LEFT.swap(0, Ordering::Relaxed) == 0 {
        return 0;
    }
    note("timer");
    1
}

static TIMER: HostSource = HostSource {
    run_ready: timer_run,
    alive: never,
    limit: limit_none,
    settle: None,
};

#[test]
fn sources_ready_together_run_and_dispatch_in_kind_order() {
    let _g = setup();
    let wc = CHILD.open(1, child_done);
    let wn = NET.open(1, net_done);
    unsafe {
        assert_eq!(torajs_syscall::write(wn, b"x").unwrap(), 1);
        assert_eq!(torajs_syscall::write(wc, b"x").unwrap(), 1);
        // installed out of kind order
        __torajs_host_source_install(KIND_TIMER, &TIMER);
        __torajs_host_source_install(KIND_NET, &NET_SOURCE);
        __torajs_host_source_install(KIND_CHILD, &CHILD_SOURCE);
        __torajs_host_source_install(KIND_FINREG, &FINREG);
    }
    FINREG_LEFT.store(1, Ordering::Relaxed);
    TIMER_LEFT.store(1, Ordering::Relaxed);
    unsafe { __torajs_host_jobs_run_until_idle() };
    let want = [
        "finreg",
        "microtask",
        "timer",
        "limit",
        "limit",
        "child wake",
        "net wake",
        "microtask after wake",
        "microtask after wake",
    ];
    assert_eq!(events(), want);
    CHILD.close(wc);
    NET.close(wn);
}

#[test]
fn the_uncaught_checkpoint_runs_the_ready_jobs_and_never_waits() {
    let _g = setup();
    // alive, with a pipe nobody writes: a wait would never end
    let w = CHILD.open(1, child_done);
    FINREG_LEFT.store(1, Ordering::Relaxed);
    unsafe {
        __torajs_host_source_install(KIND_FINREG, &FINREG);
        __torajs_host_source_install(KIND_CHILD, &CHILD_SOURCE);
        __torajs_host_jobs_run_ready();
    }
    // the child is asked its limit, which is not zero: no wait
    assert_eq!(events(), ["finreg", "microtask", "limit"]);
    CHILD.left.store(0, Ordering::Relaxed);
    CHILD.close(w);
}

/// A source with a job between turns: its next turn is ready after a
/// zero wait, which the uncaught checkpoint still makes.
static TURNS_LEFT: AtomicI32 = AtomicI32::new(0);
static TURN_READY: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn turn_run() -> i32 {
    if TURN_READY.swap(0, Ordering::Relaxed) == 0 {
        return 0;
    }
    note("turn");
    1
}

unsafe extern "C" fn turn_alive() -> i32 {
    i32::from(TURNS_LEFT.load(Ordering::Relaxed) != 0)
}

unsafe extern "C" fn turn_limit() -> i32 {
    0
}

unsafe extern "C" fn turn_settle() {
    if TURNS_LEFT.load(Ordering::Relaxed) != 0 {
        TURNS_LEFT.fetch_sub(1, Ordering::Relaxed);
        TURN_READY.store(1, Ordering::Relaxed);
    }
}

static TURNS: HostSource = HostSource {
    run_ready: turn_run,
    alive: turn_alive,
    limit: turn_limit,
    settle: Some(turn_settle),
};

#[test]
fn the_uncaught_checkpoint_polls_for_a_source_that_asks_no_wait() {
    let _g = setup();
    TURN_READY.store(1, Ordering::Relaxed);
    TURNS_LEFT.store(2, Ordering::Relaxed);
    unsafe {
        __torajs_host_source_install(KIND_TIMER, &TURNS);
        __torajs_host_jobs_run_ready();
    }
    assert_eq!(events(), ["turn", "turn", "turn"]);
    assert_eq!(__torajs_host_alive(), 0);
}

/// A source alive for one wait, with nothing to wait on (a zero limit),
/// whose settle notes its name.
macro_rules! settling_source {
    ($name:ident, $left:ident, $note:literal) => {
        static $left: AtomicI32 = AtomicI32::new(0);
        static $name: HostSource = {
            unsafe extern "C" fn alive() -> i32 {
                i32::from($left.load(Ordering::Relaxed) != 0)
            }
            unsafe extern "C" fn limit() -> i32 {
                0
            }
            unsafe extern "C" fn settle() {
                $left.store(0, Ordering::Relaxed);
                note($note);
            }
            HostSource {
                run_ready: never,
                alive,
                limit,
                settle: Some(settle),
            }
        };
    };
}

settling_source!(CHILD_SETTLING, CHILD_SETTLES, "child settle");
settling_source!(TIMER_SETTLING, TIMER_SETTLES, "timer settle");

#[test]
fn sources_settle_in_kind_order_whatever_order_they_were_installed_in() {
    let _g = setup();
    CHILD_SETTLES.store(1, Ordering::Relaxed);
    TIMER_SETTLES.store(1, Ordering::Relaxed);
    unsafe {
        // installed out of kind order
        __torajs_host_source_install(KIND_TIMER, &TIMER_SETTLING);
        __torajs_host_source_install(KIND_CHILD, &CHILD_SETTLING);
        __torajs_host_jobs_run_until_idle();
    }
    assert_eq!(events(), ["child settle", "timer settle"]);
    assert_eq!(__torajs_host_alive(), 0);
}
