//! `setImmediate` / `clearImmediate`, as bun runs them: an immediate is
//! a timer cell flagged [`FLAG_IMMEDIATE`](torajs_abi::timeout::FLAG_IMMEDIATE)
//! that waits in a first-in first-out queue instead of the heap. Each
//! turn of the loop runs the immediates queued before the turn began
//! ([`crate::tick`]); one an immediate queues runs on the next turn.
//!
//! The ids are the timers' own (one counter for both), but neither
//! clear reaches across: `clearTimeout` leaves an immediate alone,
//! `clearImmediate` a timer, and `clearImmediate` takes no number.
//!
//! The queue lives in four atomics, taken into a [`Queue`] for one
//! operation and put back before anything that can run user code.

use core::ffi::{CStr, c_void};
use core::ptr;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

use torajs_abi::nanbox::VALUE_UNDEFINED;

use crate::cell::{self, ARMED, DONE, Kind, RUNNING, Timeout};
use crate::source;

unsafe extern "C" {
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(size: usize) -> *mut c_void;
    #[link_name = "__torajs_libc_free"]
    fn free(p: *mut c_void);
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
}

static BUF: AtomicPtr<*mut Timeout> = AtomicPtr::new(ptr::null_mut());
static HEAD: AtomicUsize = AtomicUsize::new(0);
static LEN: AtomicUsize = AtomicUsize::new(0);
static CAP: AtomicUsize = AtomicUsize::new(0);

/// A ring of cell pointers over a power-of-two capacity, each holding
/// one reference.
pub(crate) struct Queue {
    buf: *mut *mut Timeout,
    head: usize,
    len: usize,
    cap: usize,
}

impl Queue {
    #[cfg(test)]
    pub(crate) const fn new() -> Queue {
        Queue {
            buf: ptr::null_mut(),
            head: 0,
            len: 0,
            cap: 0,
        }
    }

    /// The program's queue, until [`Queue::put_back`].
    pub(crate) fn take() -> Queue {
        Queue {
            buf: BUF.load(Ordering::Relaxed),
            head: HEAD.load(Ordering::Relaxed),
            len: LEN.load(Ordering::Relaxed),
            cap: CAP.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn put_back(self) {
        BUF.store(self.buf, Ordering::Relaxed);
        HEAD.store(self.head, Ordering::Relaxed);
        LEN.store(self.len, Ordering::Relaxed);
        CAP.store(self.cap, Ordering::Relaxed);
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn push_back(&mut self, t: *mut Timeout) {
        if self.len == self.cap {
            self.grow();
        }
        let i = (self.head + self.len) & (self.cap - 1);
        // SAFETY: `i` < `cap`
        unsafe { self.buf.add(i).write(t) };
        self.len += 1;
    }

    pub(crate) fn pop_front(&mut self) -> Option<*mut Timeout> {
        if self.len == 0 {
            return None;
        }
        // SAFETY: `head` < `cap` and holds a pushed entry
        let t = unsafe { self.buf.add(self.head).read() };
        self.head = (self.head + 1) & (self.cap - 1);
        self.len -= 1;
        Some(t)
    }

    #[cold]
    fn grow(&mut self) {
        let cap = if self.cap == 0 { 16 } else { self.cap * 2 };
        let buf =
            unsafe { malloc(cap * core::mem::size_of::<*mut Timeout>()) } as *mut *mut Timeout;
        for k in 0..self.len {
            // SAFETY: both indices are in bounds of their buffers
            unsafe {
                buf.add(k)
                    .write(self.buf.add((self.head + k) & (self.cap - 1)).read())
            };
        }
        if !self.buf.is_null() {
            unsafe { free(self.buf as *mut c_void) };
        }
        self.buf = buf;
        self.head = 0;
        self.cap = cap;
    }
}

/// `setImmediate(cb, ...args)` over its argument list: the immediate,
/// boxed and owned by the caller; undefined with a TypeError pending
/// when `cb` is not callable.
///
/// # Safety
/// `argv` holds `argc` live AnyValues, which stay the caller's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_immediate_set(argv: *const u64, argc: i64) -> u64 {
    let cb = if argc > 0 {
        unsafe { argv.read() }
    } else {
        VALUE_UNDEFINED
    };
    let Some(callback) = (unsafe { crate::take_callable(cb) }) else {
        let msg: &CStr = c"setImmediate expects a function";
        unsafe { __torajs_throw_type_error(msg.as_ptr()) };
        return VALUE_UNDEFINED;
    };
    let (args, n) = unsafe { crate::own_args(argv, argc, 1) };
    unsafe {
        let t = cell::alloc(callback, args, n, 0, Kind::Immediate);
        source::install();
        source::queue(t);
        // the caller's reference, beside the queue's
        (*t).header.refcount += 1;
        t as u64
    }
}

/// `clearImmediate(v)` over its argument list: an immediate that has
/// not run yet never runs. Anything else, a timer or a number
/// included, is ignored.
///
/// # Safety
/// `argv` holds `argc` live AnyValues, which stay the caller's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_immediate_clear(argv: *const u64, argc: i64) {
    if argc < 1 {
        return;
    }
    let Some(t) = cell::from_any(unsafe { argv.read() }) else {
        return;
    };
    unsafe {
        if !(*t).immediate() {
            return;
        }
        match (*t).state {
            // the queue keeps its reference until the turn comes
            ARMED => source::unqueue(t),
            RUNNING => (*t).state = cell::CLEARED,
            _ => debug_assert!(matches!((*t).state, DONE | cell::FIRED | cell::CLEARED)),
        }
    }
}
