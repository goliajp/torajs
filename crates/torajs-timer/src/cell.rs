//! The `Timeout` cell (`Tag::Timeout`): what `setTimeout` and
//! `setInterval` answer and `clearTimeout` / `clearInterval` take.
//!
//! The cell owns its callback and arguments only while it is armed or
//! running, and the timer heap holds one reference to it for exactly
//! that span. A program's own references can therefore never be the
//! last while the cell owns anything, so the universal drop's leaf arm
//! (rc-dec, then free the block) and the collector's leaf treatment are
//! right for it: neither needs a Timeout arm, and a program that sets
//! no timer links nothing of this crate through them.

use core::ffi::c_void;

use torajs_abi::{HeapHeader, Tag};

unsafe extern "C" {
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(size: usize) -> *mut c_void;
}

/// Armed: in the heap, holding the heap's reference.
pub(crate) const ARMED: u32 = 1;
/// Its callback is running; the runner holds the heap's reference.
pub(crate) const RUNNING: u32 = 2;
/// Cleared while running: the runner releases it instead of re-arming.
pub(crate) const CLEARED: u32 = 3;
/// Fired or cleared; it owns nothing.
pub(crate) const DONE: u32 = 4;

#[repr(C)]
pub(crate) struct Timeout {
    pub(crate) header: HeapHeader,
    /// Expiry, in milliseconds of the monotonic clock.
    pub(crate) when: u64,
    /// The order of its arming: among timers due in the same
    /// millisecond, the lower runs first.
    pub(crate) seq: u64,
    /// The repeat period in milliseconds; 0 for a one-shot timer.
    pub(crate) period: u64,
    /// The callback, an owned AnyValue while armed or running.
    pub(crate) callback: u64,
    /// `argc` owned AnyValues, or null when there are none.
    pub(crate) args: *mut u64,
    pub(crate) argc: u32,
    pub(crate) state: u32,
    /// Its index in the heap while armed.
    pub(crate) slot: usize,
}

const _: () = assert!(core::mem::size_of::<Timeout>() == 64);

/// A new cell with one reference (the heap's, once armed), owning
/// `callback` and the `argc` values at `args`.
///
/// # Safety
/// `args` is null or a block from `__torajs_libc_malloc` holding
/// `argc` owned values.
pub(crate) unsafe fn alloc(callback: u64, args: *mut u64, argc: u32, period: u64) -> *mut Timeout {
    let t = unsafe { malloc(core::mem::size_of::<Timeout>()) } as *mut Timeout;
    unsafe {
        t.write(Timeout {
            header: HeapHeader::new(Tag::Timeout),
            when: 0,
            seq: 0,
            period,
            callback,
            args,
            argc,
            state: DONE,
            slot: 0,
        })
    };
    t
}

/// The Timeout cell `v` boxes, or None.
pub(crate) fn from_any(v: u64) -> Option<*mut Timeout> {
    if !torajs_abi::nanbox::is_cell(v) {
        return None;
    }
    let t = v as *mut Timeout;
    // SAFETY: a cell box points at a live heap block
    (unsafe { (*t).header.type_tag } == Tag::Timeout as u16).then_some(t)
}
