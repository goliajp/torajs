//! The process-wide waiter lists behind `Atomics.wait` and
//! `Atomics.notify`.
//!
//! A waiter is keyed by (block header address, byte offset) and lives
//! on the waiting thread's stack, linked into one of 256 buckets, each
//! guarded by its own lock. The list order is the wake order. Each
//! waiter sleeps in the kernel on its own state word, so a wake reaches
//! exactly the waiter it is meant for.
//!
//! State word: 0 = waiting; 1 = taken off the list by a notify that will
//! still touch the record; 2 = that notify is done with it. A waiter
//! leaves only after seeing 2, or after taking itself off the list
//! under the bucket lock while still 0, so a record stays valid for as
//! long as any notify can reach it.
//!
//! Invariant: while a record is on a list, someone holds a count of its
//! block for it, so a block's address cannot be reused while waiters
//! for it remain.

use core::ptr::null_mut;
use core::sync::atomic::{AtomicU32, Ordering};

use torajs_mutex::Mutex;
use torajs_syscall::{monotonic_hz, monotonic_ticks};

use crate::atomics_shared;
use crate::block::BlockRef;
use crate::sys;
use crate::timeout::{Timeout, chunk_with_cap, deadline_ticks, remaining_us};
use crate::width::Width;

const WAITING: u32 = 0;
const TAKEN: u32 = 1;
const RELEASED: u32 = 2;

type Key = (usize, u64);

struct Waiter {
    next: *mut Waiter,
    prev: *mut Waiter,
    key: Key,
    state: AtomicU32,
}

struct Queue {
    head: *mut Waiter,
    tail: *mut Waiter,
}

// SAFETY: the records a queue points to are only touched under its
// bucket lock, or through the hand-off protocol of the state word
unsafe impl Send for Queue {}

impl Queue {
    unsafe fn push_back(&mut self, w: *mut Waiter) {
        unsafe {
            (*w).prev = self.tail;
            (*w).next = null_mut();
            if self.tail.is_null() {
                self.head = w;
            } else {
                (*self.tail).next = w;
            }
        }
        self.tail = w;
    }

    unsafe fn unlink(&mut self, w: *mut Waiter) {
        unsafe {
            let (prev, next) = ((*w).prev, (*w).next);
            if prev.is_null() {
                self.head = next;
            } else {
                (*prev).next = next;
            }
            if next.is_null() {
                self.tail = prev;
            } else {
                (*next).prev = prev;
            }
        }
    }

    #[cfg(debug_assertions)]
    fn contains(&self, w: *mut Waiter) -> bool {
        let mut p = self.head;
        while !p.is_null() {
            if p == w {
                return true;
            }
            p = unsafe { (*p).next };
        }
        false
    }

    #[cfg(any(test, debug_assertions))]
    fn count(&self, pred: impl Fn(Key) -> bool) -> usize {
        let mut n = 0;
        let mut p = self.head;
        while !p.is_null() {
            if pred(unsafe { (*p).key }) {
                n += 1;
            }
            p = unsafe { (*p).next };
        }
        n
    }
}

struct Bucket {
    queue: Mutex<Queue>,
}

impl Bucket {
    const fn new() -> Bucket {
        Bucket {
            queue: Mutex::new(Queue {
                head: null_mut(),
                tail: null_mut(),
            }),
        }
    }
}

// all zero bits: no run-time initialization
static TABLE: [Bucket; 256] = [const { Bucket::new() }; 256];

fn bucket(key: Key) -> &'static Bucket {
    let x = (key.0 as u64 ^ key.1.rotate_left(32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    &TABLE[((x ^ (x >> 29) ^ (x >> 47)) & 0xFF) as usize]
}

/// The value a waiter expects at its offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expected {
    I32(i32),
    I64(i64),
}

/// How a wait ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitResult {
    Ok,
    NotEqual,
    TimedOut,
}

/// The longest single kernel sleep of a finite wait, in microseconds:
/// the kernel's own limit. Tests use a small cap so that every finite
/// wait in them runs through the chunked path.
#[cfg(not(test))]
const CHUNK_CAP: u32 = u32::MAX;
#[cfg(test)]
const CHUNK_CAP: u32 = 1_000;

/// `Atomics.wait` on a thread that may block. `off` is the byte index in the
/// buffer's data (element index times width plus the view's byte
/// offset), a multiple of the expected value's width inside the block.
pub fn wait(block: BlockRef<'_>, off: u64, expected: Expected, t: Timeout) -> WaitResult {
    let key = (block.addr(), off);
    let b = bucket(key);
    let mut q = b.queue.lock();
    let bytes = block.bytes();
    let equal = unsafe {
        match expected {
            Expected::I32(v) => {
                atomics_shared::load(bytes, off as usize, Width::W4) == v as u32 as u64
            }
            Expected::I64(v) => atomics_shared::load(bytes, off as usize, Width::W8) == v as u64,
        }
    };
    if !equal {
        return WaitResult::NotEqual;
    }
    let hz = monotonic_hz();
    let deadline = match t {
        Timeout::Micros(0) => return WaitResult::TimedOut,
        Timeout::Micros(us) => Some(deadline_ticks(monotonic_ticks(), us, hz)),
        Timeout::Infinite => None,
    };
    let mut rec = Waiter {
        next: null_mut(),
        prev: null_mut(),
        key,
        state: AtomicU32::new(WAITING),
    };
    // from here on the record is reached only through this pointer, and
    // it must not move until the wait returns
    // a thread blocked here is stopped only by setting its termination flag
    // and waking it; it then unlinks this record under the bucket lock
    // itself before its stack unwinds
    let w: *mut Waiter = &mut rec;
    unsafe { q.push_back(w) };
    drop(q);

    let state = unsafe { &(*w).state };
    loop {
        if state.load(Ordering::Acquire) != WAITING {
            break;
        }
        let chunk = match deadline {
            None => 0,
            Some(d) => match remaining_us(d, monotonic_ticks(), hz) {
                0 => break,
                r => chunk_with_cap(r, CHUNK_CAP),
            },
        };
        sys::wait_us(state, WAITING, chunk);
    }

    let mut q = b.queue.lock();
    if state.load(Ordering::Acquire) == WAITING {
        #[cfg(debug_assertions)]
        debug_assert!(q.contains(w));
        unsafe { q.unlink(w) };
        return WaitResult::TimedOut;
    }
    drop(q);
    while state.load(Ordering::Acquire) == TAKEN {
        sys::wait_us(state, TAKEN, 0);
    }
    debug_assert_eq!(state.load(Ordering::Acquire), RELEASED);
    WaitResult::Ok
}

/// `Atomics.notify`: wakes up to `count` waiters on (`block`, `off`) in
/// the order they began waiting (`u64::MAX` = all); returns how many.
pub fn notify(block: BlockRef<'_>, off: u64, count: u64) -> u64 {
    let key = (block.addr(), off);
    let b = bucket(key);
    let mut n = 0u64;
    let mut taken: *mut Waiter = null_mut();
    let mut taken_tail: *mut Waiter = null_mut();
    let mut q = b.queue.lock();
    let mut p = q.head;
    while !p.is_null() && n < count {
        unsafe {
            let next = (*p).next;
            if (*p).key == key {
                q.unlink(p);
                (*p).next = null_mut();
                if taken_tail.is_null() {
                    taken = p;
                } else {
                    (*taken_tail).next = p;
                }
                taken_tail = p;
                (*p).state.store(TAKEN, Ordering::Relaxed);
                n += 1;
            }
            p = next;
        }
    }
    drop(q);
    // outside the lock: no system call holds up the bucket. A record
    // is last touched by the store of RELEASED; after it the waiter may
    // return and its frame be reused, so only the address goes on to
    // the kernel
    let mut p = taken;
    while !p.is_null() {
        unsafe {
            let next = (*p).next;
            let addr = (*p).state.as_ptr() as usize;
            (*p).state.store(RELEASED, Ordering::Release);
            sys::wake(addr);
            p = next;
        }
    }
    n
}

/// Whether no waiter for the block at `addr` is on any list.
#[cfg(any(test, debug_assertions))]
pub(crate) fn no_waiters_for(addr: usize) -> bool {
    TABLE
        .iter()
        .all(|b| b.queue.lock().count(|k| k.0 == addr) == 0)
}

/// Waiters on (`block`, `off`) still on their list.
#[cfg(test)]
pub(crate) fn waiter_count(block: BlockRef<'_>, off: u64) -> usize {
    let key = (block.addr(), off);
    bucket(key).queue.lock().count(|k| k == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::SharedBlock;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize};
    use std::thread;
    use std::time::{Duration, Instant};
    use std::vec::Vec;

    fn block() -> SharedBlock {
        SharedBlock::new(64, None).unwrap()
    }

    /// Spins until `off` has `n` waiters; panics after ten seconds
    /// rather than hanging the test run.
    fn await_waiters(b: &SharedBlock, off: u64, n: usize) {
        let start = Instant::now();
        while waiter_count(b.as_ref(), off) != n {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "waiters never reached {n}"
            );
            thread::sleep(Duration::from_micros(50));
        }
    }

    fn spawn_waiter(b: &SharedBlock, off: u64, t: Timeout) -> thread::JoinHandle<WaitResult> {
        let b = b.clone();
        thread::spawn(move || wait(b.as_ref(), off, Expected::I32(0), t))
    }

    #[test]
    fn mismatched_value_returns_at_once() {
        let b = block();
        unsafe { atomics_shared::store(b.as_ref().bytes(), 8, Width::W8, 5) };
        let r = b.as_ref();
        assert_eq!(
            wait(r, 8, Expected::I32(4), Timeout::Infinite),
            WaitResult::NotEqual
        );
        assert_eq!(
            wait(r, 8, Expected::I64(4), Timeout::Infinite),
            WaitResult::NotEqual
        );
        assert_eq!(
            wait(r, 8, Expected::I64(5), Timeout::Micros(0)),
            WaitResult::TimedOut
        );
        // a negative i32 compares against the zero-extended word
        unsafe { atomics_shared::store(r.bytes(), 16, Width::W4, 0xFFFF_FFFF) };
        assert_eq!(
            wait(r, 16, Expected::I32(-1), Timeout::Micros(0)),
            WaitResult::TimedOut
        );
        assert_eq!(waiter_count(r, 8), 0);
    }

    #[test]
    fn zero_timeout_does_not_enqueue() {
        let b = block();
        assert_eq!(
            wait(b.as_ref(), 0, Expected::I32(0), Timeout::Micros(0)),
            WaitResult::TimedOut
        );
        assert!(no_waiters_for(b.as_ref().addr()));
    }

    #[test]
    fn finite_wait_times_out_after_its_time() {
        let b = block();
        let start = Instant::now();
        let r = wait(b.as_ref(), 0, Expected::I32(0), Timeout::Micros(20_000));
        assert_eq!(r, WaitResult::TimedOut);
        assert!(start.elapsed() >= Duration::from_millis(20));
        assert_eq!(waiter_count(b.as_ref(), 0), 0);
    }

    #[test]
    fn notify_without_waiters_returns_zero() {
        let b = block();
        for count in [u64::MAX, 0, 5] {
            assert_eq!(notify(b.as_ref(), 0, count), 0);
        }
    }

    #[test]
    fn one_waiter_is_woken() {
        let b = block();
        let h = spawn_waiter(&b, 4, Timeout::Infinite);
        await_waiters(&b, 4, 1);
        assert!(!no_waiters_for(b.as_ref().addr()));
        assert_eq!(notify(b.as_ref(), 4, 1), 1);
        assert_eq!(h.join().unwrap(), WaitResult::Ok);
        assert!(no_waiters_for(b.as_ref().addr()));
    }

    #[test]
    fn waiters_wake_in_arrival_order() {
        let b = block();
        let order = Arc::new(Mutex::new(Vec::new()));
        let mut hs = Vec::new();
        for i in 0..4 {
            let (b2, order) = (b.clone(), order.clone());
            hs.push(thread::spawn(move || {
                assert_eq!(
                    wait(b2.as_ref(), 0, Expected::I32(0), Timeout::Infinite),
                    WaitResult::Ok
                );
                order.lock().push(i);
            }));
            await_waiters(&b, 0, i + 1);
        }
        for i in 0..4 {
            assert_eq!(notify(b.as_ref(), 0, 1), 1);
            let start = Instant::now();
            while order.lock().len() != i + 1 {
                assert!(start.elapsed() < Duration::from_secs(10));
                thread::sleep(Duration::from_micros(50));
            }
        }
        for h in hs {
            h.join().unwrap();
        }
        assert_eq!(*order.lock(), [0, 1, 2, 3]);
    }

    #[test]
    fn notify_counts_are_capped_by_waiters() {
        let b = block();
        let hs: Vec<_> = (0..4)
            .map(|_| spawn_waiter(&b, 0, Timeout::Infinite))
            .collect();
        await_waiters(&b, 0, 4);
        assert_eq!(notify(b.as_ref(), 0, 0), 0);
        assert_eq!(notify(b.as_ref(), 0, 2), 2);
        assert_eq!(notify(b.as_ref(), 0, 10), 2);
        for h in hs {
            assert_eq!(h.join().unwrap(), WaitResult::Ok);
        }
    }

    #[test]
    fn notify_all_wakes_every_waiter() {
        let b = block();
        let hs: Vec<_> = (0..3)
            .map(|_| spawn_waiter(&b, 0, Timeout::Infinite))
            .collect();
        await_waiters(&b, 0, 3);
        assert_eq!(notify(b.as_ref(), 0, u64::MAX), 3);
        for h in hs {
            assert_eq!(h.join().unwrap(), WaitResult::Ok);
        }
    }

    #[test]
    fn notify_reaches_only_its_offset() {
        let b = block();
        let h0 = spawn_waiter(&b, 0, Timeout::Infinite);
        let h8 = spawn_waiter(&b, 8, Timeout::Infinite);
        await_waiters(&b, 0, 1);
        await_waiters(&b, 8, 1);
        assert_eq!(notify(b.as_ref(), 8, u64::MAX), 1);
        assert_eq!(h8.join().unwrap(), WaitResult::Ok);
        assert_eq!(waiter_count(b.as_ref(), 0), 1);
        assert_eq!(notify(b.as_ref(), 0, u64::MAX), 1);
        assert_eq!(h0.join().unwrap(), WaitResult::Ok);
    }

    /// Woken waiters wait again at once; one notify must not count or
    /// wake any thread twice.
    #[test]
    fn rewaiting_during_notify_is_not_woken_twice() {
        let b = block();
        let stop = Arc::new(AtomicBool::new(false));
        let hs: Vec<_> = (0..100)
            .map(|_| {
                let (b, stop) = (b.clone(), stop.clone());
                thread::spawn(move || {
                    loop {
                        let r = wait(b.as_ref(), 0, Expected::I32(0), Timeout::Infinite);
                        assert_eq!(r, WaitResult::Ok);
                        if stop.load(Ordering::Acquire) {
                            break;
                        }
                    }
                })
            })
            .collect();
        for round in 0..200 {
            await_waiters(&b, 0, 100);
            if round == 199 {
                stop.store(true, Ordering::Release);
            }
            assert_eq!(notify(b.as_ref(), 0, u64::MAX), 100, "round {round}");
        }
        for h in hs {
            h.join().unwrap();
        }
    }

    #[test]
    fn contended_bucket_lock_counts_exactly() {
        struct Counter(core::cell::UnsafeCell<u64>);
        unsafe impl Sync for Counter {}
        let counter = Arc::new(Counter(core::cell::UnsafeCell::new(0)));
        let hs: Vec<_> = (0..8)
            .map(|_| {
                let counter = counter.clone();
                thread::spawn(move || {
                    for _ in 0..100_000 {
                        let _g = TABLE[7].queue.lock();
                        unsafe { *counter.0.get() += 1 };
                    }
                })
            })
            .collect();
        for h in hs {
            h.join().unwrap();
        }
        assert_eq!(unsafe { *counter.0.get() }, 800_000);
    }

    /// A waiter times out exactly when the racing notify did not take it.
    #[test]
    fn timeout_racing_notify_agrees() {
        let b = block();
        for i in 0..2_000u64 {
            let h = spawn_waiter(&b, 0, Timeout::Micros(1_000));
            thread::sleep(Duration::from_micros(800 + (i % 5) * 100));
            let n = notify(b.as_ref(), 0, 1);
            let r = h.join().unwrap();
            assert_eq!(
                r == WaitResult::Ok,
                n == 1,
                "iteration {i}: {r:?}, notify {n}"
            );
        }
        assert_eq!(waiter_count(b.as_ref(), 0), 0);
    }

    /// Short-lived waiters whose stack frames are reused right away,
    /// against notifiers that release records outside the lock: every
    /// wake a notify reports is seen by exactly one waiter.
    #[test]
    fn short_lived_waiters_against_notifiers() {
        let b = block();
        let woken = Arc::new(AtomicU64::new(0));
        let reported = Arc::new(AtomicU64::new(0));
        let live = Arc::new(AtomicUsize::new(8));
        let waiters: Vec<_> = (0..8)
            .map(|_| {
                let (b, woken, live) = (b.clone(), woken.clone(), live.clone());
                thread::spawn(move || {
                    for _ in 0..2_000 {
                        if wait(b.as_ref(), 0, Expected::I32(0), Timeout::Micros(50))
                            == WaitResult::Ok
                        {
                            woken.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    live.fetch_sub(1, Ordering::Release);
                })
            })
            .collect();
        let notifiers: Vec<_> = (0..2)
            .map(|i| {
                let (b, reported, live) = (b.clone(), reported.clone(), live.clone());
                thread::spawn(move || {
                    while live.load(Ordering::Acquire) != 0 {
                        let count = if i == 0 { 1 } else { u64::MAX };
                        reported.fetch_add(notify(b.as_ref(), 0, count), Ordering::Relaxed);
                    }
                })
            })
            .collect();
        for h in waiters.into_iter().chain(notifiers) {
            h.join().unwrap();
        }
        assert_eq!(
            woken.load(Ordering::Relaxed),
            reported.load(Ordering::Relaxed)
        );
        assert!(no_waiters_for(b.as_ref().addr()));
    }

    #[test]
    fn long_waits_are_split_into_chunks() {
        const { assert!(CHUNK_CAP as u64 * 4 < 5_000) };
        let b = block();
        let start = Instant::now();
        let r = wait(b.as_ref(), 0, Expected::I32(0), Timeout::Micros(5_000));
        assert_eq!(r, WaitResult::TimedOut);
        assert!(start.elapsed() >= Duration::from_millis(5));
    }
}
