//! Step and close entries of the IterHelper kinds that only a static
//! mints (`Iterator.zip` / `zipKeyed`, `Iterator.concat`).
//!
//! The helper protocol (`next` / `return` on any IterHelper cell) is
//! linked into every program that can reach an iterator at all, so a
//! direct call from it to a kind's step would link that kind's whole
//! step into programs that never call the static. Instead the static
//! publishes its entries as it mints a cell, and the protocol calls
//! through the slot: only the static names the code, and a program
//! that never reaches the static links none of it. A cell of such a
//! kind exists only after its static ran, so the slot is always set
//! when the protocol reads it.

use core::ffi::c_void;
use core::sync::atomic::AtomicPtr;
use core::sync::atomic::Ordering::Relaxed;

use crate::nanbox::AnyValue;

/// One protocol step: 1 with `*out` owning the value, 0 on done /
/// pending throw (the `iter_helper_step` contract).
pub(crate) type StepFn = unsafe fn(*mut c_void, *mut AnyValue) -> i64;
/// The return() face's close of whatever the cell still holds open.
pub(crate) type CloseFn = unsafe fn(*mut c_void);

/// A kind's two entries. The stored value is a constant code address
/// and a cell reaches any other reader only after the store, so
/// relaxed slots are enough.
pub(crate) struct MintedEntries {
    step: AtomicPtr<()>,
    close: AtomicPtr<()>,
}

pub(crate) static ZIP: MintedEntries = MintedEntries::new();
pub(crate) static CONCAT: MintedEntries = MintedEntries::new();

impl MintedEntries {
    const fn new() -> Self {
        MintedEntries {
            step: AtomicPtr::new(core::ptr::null_mut()),
            close: AtomicPtr::new(core::ptr::null_mut()),
        }
    }

    /// Called by the static right before it mints a cell. The stores
    /// go through black_box: a slot that only ever holds one known
    /// address is folded back into a direct call at every load, which
    /// links the code again.
    pub(crate) fn publish(&self, step: StepFn, close: CloseFn) {
        self.step
            .store(core::hint::black_box(step as *mut ()), Relaxed);
        self.close
            .store(core::hint::black_box(close as *mut ()), Relaxed);
    }

    /// # Safety
    /// `ptr` is a live IterHelper cell of this kind (so its static has
    /// published); `out` is writable.
    pub(crate) unsafe fn step(&self, ptr: *mut c_void, out: *mut AnyValue) -> i64 {
        unsafe {
            let step = core::mem::transmute::<*mut (), StepFn>(self.step.load(Relaxed));
            step(ptr, out)
        }
    }

    /// # Safety
    /// `ptr` is a live IterHelper cell of this kind.
    pub(crate) unsafe fn close(&self, ptr: *mut c_void) {
        unsafe {
            let close = core::mem::transmute::<*mut (), CloseFn>(self.close.load(Relaxed));
            close(ptr)
        }
    }
}
