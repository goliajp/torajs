//! One FIFO of `{fn, arg}` jobs: a power-of-two ring (32 slots at its
//! first push) indexed by free-running pop and push counts, doubling
//! when full. The microtask queue is one; each instance is a `static`.

use core::ffi::c_void;
use core::ptr;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

use super::{MicrotaskFn, realloc};

/// One queue entry: a function pointer + the i64 arg slot.
#[repr(C)]
#[derive(Copy, Clone)]
pub(crate) struct Job {
    pub(crate) fn_: MicrotaskFn,
    pub(crate) arg: i64,
}

/// The pending jobs are the counts `head..tail`; a job's slot is its
/// count masked by `cap - 1`. In C layout, the two counts first: a
/// running promise job reads them in place under the exported name of
/// the microtask queue (torajs-promise `reaction::queue`).
#[repr(C)]
pub struct Ring {
    /// Count of jobs popped.
    head: AtomicUsize,
    /// Count of jobs pushed.
    tail: AtomicUsize,
    /// Capacity in entries: 0, or a power of two from 32.
    cap: AtomicUsize,
    /// NULL until the first push; `realloc`'d to `cap` entries on growth.
    buf: AtomicPtr<Job>,
}

impl Ring {
    pub(crate) const fn new() -> Ring {
        Ring {
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            cap: AtomicUsize::new(0),
            buf: AtomicPtr::new(ptr::null_mut()),
        }
    }

    /// `(pop count, push count)`.
    pub fn counts(&self) -> (usize, usize) {
        (
            self.head.load(Ordering::Relaxed),
            self.tail.load(Ordering::Relaxed),
        )
    }

    #[inline(always)]
    pub(crate) fn is_empty(&self) -> bool {
        self.head.load(Ordering::Relaxed) == self.tail.load(Ordering::Relaxed)
    }

    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        self.tail.load(Ordering::Relaxed) - self.head.load(Ordering::Relaxed)
    }

    /// Restart the counts (the ring is empty).
    #[inline(always)]
    pub(crate) fn reset(&self) {
        self.head.store(0, Ordering::Relaxed);
        self.tail.store(0, Ordering::Relaxed);
    }

    /// Push `job` at the tail; a full ring doubles first, and the first
    /// push of all runs `first` once.
    #[inline(always)]
    pub(crate) fn push(&self, job: Job, first: impl FnOnce()) {
        // the four fields read up front, off one base address
        let tail = self.tail.load(Ordering::Relaxed);
        let cap = self.cap.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Relaxed);
        let buf = self.buf.load(Ordering::Relaxed);
        if tail - head == cap {
            return grow_and_push(job, first, self);
        }
        unsafe { *buf.add(tail & (cap - 1)) = job };
        self.tail.store(tail + 1, Ordering::Relaxed);
    }

    /// Pop the job at the head.
    ///
    /// # Safety
    /// The ring is not empty.
    #[inline(always)]
    pub(crate) unsafe fn pop(&self) -> Job {
        let head = self.head.load(Ordering::Relaxed);
        // a job may grow the ring, so its geometry is read per pop
        let slot = head & (self.cap.load(Ordering::Relaxed) - 1);
        let job = unsafe { *self.buf.load(Ordering::Relaxed).add(slot) };
        self.head.store(head + 1, Ordering::Relaxed);
        job
    }
}

/// The ring is full: double it, then push `job`. The pending jobs keep
/// their order — the run that wrapped to the front of the old ring moves
/// up behind its end, where the doubled mask finds it, and the counters
/// restart from the old head slot. The ring comes last: `job` stays in
/// the registers the caller received it in.
#[cold]
#[inline(never)]
fn grow_and_push(job: Job, first: impl FnOnce(), ring: &Ring) {
    let cap = ring.cap.load(Ordering::Relaxed);
    let new_cap = if cap == 0 {
        first();
        32
    } else {
        cap * 2
    };
    let elem = core::mem::size_of::<Job>();
    let old = ring.buf.load(Ordering::Relaxed);
    let buf = unsafe { realloc(old as *mut c_void, cap * elem, new_cap * elem) } as *mut Job;
    let head = ring.head.load(Ordering::Relaxed) & cap.wrapping_sub(1);
    unsafe { ptr::copy_nonoverlapping(buf, buf.add(cap), head) };
    let tail = head + cap;
    unsafe { *buf.add(tail) = job };
    ring.buf.store(buf, Ordering::Relaxed);
    ring.cap.store(new_cap, Ordering::Relaxed);
    ring.head.store(head, Ordering::Relaxed);
    ring.tail.store(tail + 1, Ordering::Relaxed);
}
