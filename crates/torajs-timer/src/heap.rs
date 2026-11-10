//! The armed timers, a binary min-heap of cell pointers ordered by
//! `(when, seq)`: the earliest expiry first, and among timers due in
//! the same millisecond the one armed first (HTML §8.6 step 15 runs
//! timers in the order they were set; node and bun do the same). Each
//! cell records its index, so clearing one is a removal from the
//! middle rather than a search.
//!
//! The program's heap lives in three atomics, taken into a [`Heap`]
//! for one operation and put back before anything that can run user
//! code: a callback that sets or clears a timer takes it afresh.

use core::ffi::c_void;
use core::ptr;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

use crate::cell::Timeout;

unsafe extern "C" {
    #[link_name = "__torajs_realloc"]
    fn realloc(p: *mut c_void, old_size: usize, new_size: usize) -> *mut c_void;
}

static BUF: AtomicPtr<*mut Timeout> = AtomicPtr::new(ptr::null_mut());
static LEN: AtomicUsize = AtomicUsize::new(0);
static CAP: AtomicUsize = AtomicUsize::new(0);

pub(crate) struct Heap {
    buf: *mut *mut Timeout,
    len: usize,
    cap: usize,
}

/// Whether `a` runs before `b`.
///
/// # Safety
/// Both point to live cells.
#[inline]
unsafe fn before(a: *mut Timeout, b: *mut Timeout) -> bool {
    unsafe { ((*a).when, (*a).seq) < ((*b).when, (*b).seq) }
}

impl Heap {
    #[cfg(test)]
    pub(crate) const fn new() -> Heap {
        Heap {
            buf: ptr::null_mut(),
            len: 0,
            cap: 0,
        }
    }

    /// The program's heap, until [`Heap::put_back`].
    pub(crate) fn take() -> Heap {
        Heap {
            buf: BUF.load(Ordering::Relaxed),
            len: LEN.load(Ordering::Relaxed),
            cap: CAP.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn put_back(self) {
        BUF.store(self.buf, Ordering::Relaxed);
        LEN.store(self.len, Ordering::Relaxed);
        CAP.store(self.cap, Ordering::Relaxed);
    }

    /// Whether the program's heap holds no armed timer.
    pub(crate) fn program_is_empty() -> bool {
        LEN.load(Ordering::Relaxed) == 0
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    fn at(&self, i: usize) -> *mut Timeout {
        // SAFETY: callers pass `i` < `len`
        unsafe { *self.buf.add(i) }
    }

    fn set(&mut self, i: usize, t: *mut Timeout) {
        // SAFETY: `i` < `cap`, and `t` is a live cell
        unsafe {
            *self.buf.add(i) = t;
            (*t).slot = i;
        }
    }

    /// The timer that runs next.
    pub(crate) fn peek(&self) -> Option<*mut Timeout> {
        (self.len > 0).then(|| self.at(0))
    }

    /// Arm `t`.
    ///
    /// # Safety
    /// `t` is a live cell that is not in the heap.
    pub(crate) unsafe fn push(&mut self, t: *mut Timeout) {
        if self.len == self.cap {
            self.grow();
        }
        self.len += 1;
        self.set(self.len - 1, t);
        unsafe { self.sift_up(self.len - 1) };
    }

    #[cold]
    fn grow(&mut self) {
        let elem = core::mem::size_of::<*mut Timeout>();
        let cap = if self.cap == 0 { 16 } else { self.cap * 2 };
        let old = self.buf as *mut c_void;
        self.buf = unsafe { realloc(old, self.cap * elem, cap * elem) } as *mut *mut Timeout;
        self.cap = cap;
    }

    /// Take out the timer at index `i`; it.
    ///
    /// # Safety
    /// `i` < `len`.
    pub(crate) unsafe fn remove(&mut self, i: usize) -> *mut Timeout {
        let t = self.at(i);
        self.len -= 1;
        if i < self.len {
            let last = self.at(self.len);
            self.set(i, last);
            if i > 0 && unsafe { before(last, self.at((i - 1) / 2)) } {
                unsafe { self.sift_up(i) };
            } else {
                unsafe { self.sift_down(i) };
            }
        }
        t
    }

    unsafe fn sift_up(&mut self, mut i: usize) {
        let t = self.at(i);
        while i > 0 {
            let parent = (i - 1) / 2;
            let p = self.at(parent);
            if !unsafe { before(t, p) } {
                break;
            }
            self.set(i, p);
            i = parent;
        }
        self.set(i, t);
    }

    unsafe fn sift_down(&mut self, mut i: usize) {
        let t = self.at(i);
        loop {
            let left = 2 * i + 1;
            if left >= self.len {
                break;
            }
            let right = left + 1;
            let child = if right < self.len && unsafe { before(self.at(right), self.at(left)) } {
                right
            } else {
                left
            };
            if !unsafe { before(self.at(child), t) } {
                break;
            }
            self.set(i, self.at(child));
            i = child;
        }
        self.set(i, t);
    }
}
