//! The live timers by id, for `clearTimeout(n)` / `clearInterval(n)`
//! with the number a timer coerces to: an open-addressing table of
//! cell pointers keyed by `id`, linear probing, backward-shift
//! deletion.
//!
//! It is built on the first clear by number, from the heap and the
//! running timer, and kept from then on: a program that never clears
//! a timer by number pays nothing for it. "Live" is a timer that owns
//! its callback (armed or running); [`crate::source::release`] takes a
//! timer out.

use core::ffi::c_void;
use core::ptr;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};

use crate::cell::Timeout;
use crate::heap::Heap;

unsafe extern "C" {
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(size: usize) -> *mut c_void;
    #[link_name = "__torajs_libc_free"]
    fn free(p: *mut c_void);
}

static BUILT: AtomicBool = AtomicBool::new(false);
static BUF: AtomicPtr<*mut Timeout> = AtomicPtr::new(ptr::null_mut());
static LEN: AtomicUsize = AtomicUsize::new(0);
static CAP: AtomicUsize = AtomicUsize::new(0);

pub(crate) struct Table {
    buf: *mut *mut Timeout,
    len: usize,
    cap: usize,
}

/// Fibonacci hashing of the id over a power-of-two capacity.
fn home(id: u32, cap: usize) -> usize {
    (id.wrapping_mul(0x9E37_79B9) as usize) & (cap - 1)
}

impl Table {
    #[cfg(test)]
    pub(crate) const fn new() -> Table {
        Table {
            buf: ptr::null_mut(),
            len: 0,
            cap: 0,
        }
    }

    fn take() -> Table {
        Table {
            buf: BUF.load(Ordering::Relaxed),
            len: LEN.load(Ordering::Relaxed),
            cap: CAP.load(Ordering::Relaxed),
        }
    }

    fn put_back(self) {
        BUF.store(self.buf, Ordering::Relaxed);
        LEN.store(self.len, Ordering::Relaxed);
        CAP.store(self.cap, Ordering::Relaxed);
    }

    pub(crate) fn at(&self, i: usize) -> *mut Timeout {
        // SAFETY: `i` < `cap`
        unsafe { *self.buf.add(i) }
    }

    fn set(&mut self, i: usize, t: *mut Timeout) {
        // SAFETY: `i` < `cap`
        unsafe { *self.buf.add(i) = t };
    }

    /// The index holding the timer `id`, or None.
    pub(crate) fn index_of(&self, id: u32) -> Option<usize> {
        if self.cap == 0 {
            return None;
        }
        let mut i = home(id, self.cap);
        loop {
            let t = self.at(i);
            if t.is_null() {
                return None;
            }
            // SAFETY: the table holds live cells only
            if unsafe { (*t).id } == id {
                return Some(i);
            }
            i = (i + 1) & (self.cap - 1);
        }
    }

    /// Put `t` in, growing at half load.
    pub(crate) fn insert(&mut self, t: *mut Timeout) {
        if (self.len + 1) * 2 > self.cap {
            self.grow();
        }
        // SAFETY: `t` is a live cell
        let mut i = home(unsafe { (*t).id }, self.cap);
        while !self.at(i).is_null() {
            i = (i + 1) & (self.cap - 1);
        }
        self.set(i, t);
        self.len += 1;
    }

    #[cold]
    fn grow(&mut self) {
        let cap = if self.cap == 0 { 16 } else { self.cap * 2 };
        let bytes = cap * core::mem::size_of::<*mut Timeout>();
        let old = Table {
            buf: self.buf,
            len: self.len,
            cap: self.cap,
        };
        self.buf = unsafe { malloc(bytes) } as *mut *mut Timeout;
        unsafe { ptr::write_bytes(self.buf, 0, cap) };
        self.cap = cap;
        self.len = 0;
        for i in 0..old.cap {
            let t = old.at(i);
            if !t.is_null() {
                self.insert(t);
            }
        }
        if !old.buf.is_null() {
            unsafe { free(old.buf as *mut c_void) };
        }
    }

    /// Take out the entry at `i`, shifting the probe run after it back.
    pub(crate) fn remove_at(&mut self, mut i: usize) {
        let mask = self.cap - 1;
        let mut j = i;
        loop {
            j = (j + 1) & mask;
            let t = self.at(j);
            if t.is_null() {
                break;
            }
            // SAFETY: the table holds live cells only
            let k = home(unsafe { (*t).id }, self.cap);
            // `t` may move back to `i` unless its home lies cyclically
            // in (i, j]
            let stays = if i <= j {
                i < k && k <= j
            } else {
                i < k || k <= j
            };
            if !stays {
                self.set(i, t);
                i = j;
            }
        }
        self.set(i, ptr::null_mut());
        self.len -= 1;
    }
}

/// Record a timer that has just come to own its callback.
pub(crate) fn on_live(t: *mut Timeout) {
    if BUILT.load(Ordering::Relaxed) {
        let mut tab = Table::take();
        tab.insert(t);
        tab.put_back();
    }
}

/// Forget a timer that no longer owns its callback.
pub(crate) fn on_release(t: *mut Timeout) {
    if BUILT.load(Ordering::Relaxed) {
        let mut tab = Table::take();
        // SAFETY: `t` is a live cell
        if let Some(i) = tab.index_of(unsafe { (*t).id }) {
            tab.remove_at(i);
        }
        tab.put_back();
    }
}

/// The live timer numbered `id`, building the table on first use from
/// the armed timers and `running`.
pub(crate) fn find(id: u32, running: *mut Timeout) -> Option<*mut Timeout> {
    let mut tab = Table::take();
    if !BUILT.swap(true, Ordering::Relaxed) {
        let h = Heap::take();
        for i in 0..h.len() {
            tab.insert(h.at(i));
        }
        h.put_back();
        // SAFETY: the running timer is a live cell
        if !running.is_null() && unsafe { (*running).live() } {
            tab.insert(running);
        }
    }
    let out = tab.index_of(id).map(|i| tab.at(i));
    tab.put_back();
    out
}

/// The timer number `v` names: a positive integral number, or the
/// canonical decimal spelling of one (`"7"`, not `"07"`, `" 7"` or
/// `"7.0"`), which is what bun's clear takes.
///
/// # Safety
/// `v` is a live AnyValue.
pub(crate) unsafe fn id_of(v: u64) -> Option<u32> {
    use torajs_abi::nanbox as nb;
    if nb::is_int32(v) {
        return u32::try_from(nb::as_int32(v)).ok().filter(|&n| n != 0);
    }
    if nb::is_double(v) {
        let d = nb::as_double(v);
        let n = d as u32;
        return (n != 0 && n as f64 == d).then_some(n);
    }
    if nb::is_short_str(v) {
        let bytes = nb::short_str_bytes(v);
        return decimal(&bytes[..nb::short_str_len(v) as usize]);
    }
    if nb::is_cell(v) {
        let p = v as *const torajs_abi::HeapHeader;
        if unsafe { (*p).type_tag } == torajs_abi::Tag::Str as u16 {
            let s = unsafe { torajs_rc::str_wtf8::StrWtf8::of(p.cast()) };
            return decimal(s.as_bytes());
        }
    }
    None
}

/// The number a canonical decimal spelling names, when it fits a u32
/// and is not 0.
pub(crate) fn decimal(s: &[u8]) -> Option<u32> {
    if s.is_empty() || s.len() > 10 || s[0] == b'0' || !s.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let n = s.iter().fold(0u64, |n, &b| n * 10 + u64::from(b - b'0'));
    u32::try_from(n).ok()
}
