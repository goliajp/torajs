//! `tick`: the `process.nextTick` queue ahead of the microtasks.

use super::*;
use crate::host::{
    __torajs_host_jobs_run_ready, __torajs_host_jobs_run_until_idle, __torajs_microtask_host_job,
    install_loop, reset_sources,
};
use crate::tick::{__torajs_tick_enqueue, TICKS};

static SEEN: Mutex<Vec<i64>> = Mutex::new(Vec::new());

fn seen() -> Vec<i64> {
    std::mem::take(&mut *SEEN.lock().unwrap())
}

fn setup() -> std::sync::MutexGuard<'static, ()> {
    let g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_queue();
    reset_sources();
    // the first tick of the process installed the loop; a test after a
    // reset installs it again
    install_loop();
    seen();
    g
}

unsafe extern "C" fn see(arg: i64) {
    SEEN.lock().unwrap().push(arg);
}

/// A microtask that queues the tick `arg + 1` and the microtask `arg + 2`.
unsafe extern "C" fn micro_queues_both(arg: i64) {
    SEEN.lock().unwrap().push(arg);
    unsafe {
        __torajs_tick_enqueue(see, arg + 1);
        __torajs_microtask_enqueue(Some(see), arg + 2);
    }
}

/// A tick that queues the tick `arg + 1` and the microtask `arg + 2`.
unsafe extern "C" fn tick_queues_both(arg: i64) {
    SEEN.lock().unwrap().push(arg);
    unsafe {
        __torajs_tick_enqueue(see, arg + 1);
        __torajs_microtask_enqueue(Some(see), arg + 2);
    }
}

/// The ticks go first, the ones they queue included; a tick a
/// microtask queues waits for the microtasks queued with it.
#[test]
fn the_ticks_run_ahead_of_the_microtasks_and_again_when_they_run_dry() {
    let _g = setup();
    unsafe {
        __torajs_microtask_enqueue(Some(micro_queues_both), 10);
        __torajs_tick_enqueue(tick_queues_both, 20);
        assert_eq!(__torajs_microtask_pending_count(), 2);
        __torajs_host_jobs_run_until_idle();
    }
    assert_eq!(seen(), vec![20, 21, 10, 22, 12, 11]);
    assert!(TICKS.is_empty());
    assert_eq!(unsafe { __torajs_microtask_pending_count() }, 0);
}

/// A throw out of the top level runs the ticks ready then, too.
#[test]
fn the_uncaught_checkpoint_runs_the_ticks() {
    let _g = setup();
    unsafe {
        __torajs_microtask_enqueue(Some(see), 1);
        __torajs_tick_enqueue(see, 2);
        __torajs_host_jobs_run_ready();
    }
    assert_eq!(seen(), vec![2, 1]);
}

/// A module body whose queue ran dry runs the ticks as one step.
#[test]
fn a_dry_module_body_steps_into_the_ticks() {
    let _g = setup();
    unsafe {
        __torajs_tick_enqueue(tick_queues_both, 30);
        assert_eq!(__torajs_microtask_host_job(), 1);
        assert_eq!(seen(), vec![30, 31]);
        assert_eq!(__torajs_microtask_pending_count(), 1);
        __torajs_microtask_run_until_idle();
        assert_eq!(seen(), vec![32]);
        assert_eq!(__torajs_microtask_host_job(), 0);
    }
}
