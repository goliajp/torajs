//! The `Timeout` cell (`Tag::Timeout`, layout in `torajs_abi::timeout`):
//! what `setTimeout` and `setInterval` answer and `clearTimeout` /
//! `clearInterval` take.
//!
//! The cell owns its callback and arguments only while it is armed or
//! running, and the timer heap holds one reference to it for exactly
//! that span. A program's own references can therefore never be the
//! last while the cell owns anything, so the universal drop's leaf arm
//! (rc-dec, then free the block) and the collector's leaf treatment are
//! right for it: neither needs a Timeout arm, and a program that sets
//! no timer links nothing of this crate through them.

use core::ffi::c_void;
use core::mem::offset_of;
use std::sync::atomic::{AtomicU32, Ordering};

use torajs_abi::timeout::{FLAG_REFED, FLAG_REPEAT, FLAGS_OFF, ID_OFF, SIZE};
use torajs_abi::{HeapHeader, Tag};

unsafe extern "C" {
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(size: usize) -> *mut c_void;
}

/// Armed: in the heap, holding the heap's reference.
pub(crate) const ARMED: u16 = 1;
/// Its callback is running; the runner holds the heap's reference.
pub(crate) const RUNNING: u16 = 2;
/// Cleared while running: the runner releases it instead of re-arming.
pub(crate) const CLEARED: u16 = 3;
/// Refreshed while running: the runner re-arms it at `when`, set by
/// the refresh, whether or not it repeats.
pub(crate) const REFRESHED: u16 = 4;
/// Cleared; it owns nothing.
pub(crate) const DONE: u16 = 5;
/// Fired and not re-armed; it owns nothing.
pub(crate) const FIRED: u16 = 6;

#[repr(C)]
pub(crate) struct Timeout {
    pub(crate) header: HeapHeader,
    /// Expiry, in milliseconds of the monotonic clock.
    pub(crate) when: u64,
    /// The order of its arming: among timers due in the same
    /// millisecond, the lower runs first.
    pub(crate) seq: u64,
    /// The delay in milliseconds, and an interval's repeat period.
    pub(crate) delay: u64,
    /// The callback, an owned AnyValue while armed or running.
    pub(crate) callback: u64,
    /// `argc` owned AnyValues, or null when there are none.
    pub(crate) args: *mut u64,
    pub(crate) argc: u32,
    pub(crate) state: u16,
    /// `FLAG_REFED` / `FLAG_REPEAT`.
    pub(crate) flags: u16,
    /// Its index in the heap while armed.
    pub(crate) slot: u32,
    /// The number `+timer` answers, unique in the process.
    pub(crate) id: u32,
}

const _: () = assert!(core::mem::size_of::<Timeout>() == SIZE);
const _: () = assert!(offset_of!(Timeout, id) == ID_OFF);
const _: () = assert!(offset_of!(Timeout, flags) == FLAGS_OFF);

/// The id the next timer takes; node and bun count from 1.
static NEXT_ID: AtomicU32 = AtomicU32::new(1);

impl Timeout {
    pub(crate) fn refed(&self) -> bool {
        self.flags & FLAG_REFED != 0
    }

    pub(crate) fn repeats(&self) -> bool {
        self.flags & FLAG_REPEAT != 0
    }

    /// Whether it still owns its callback (armed or running).
    pub(crate) fn live(&self) -> bool {
        !matches!(self.state, DONE | FIRED)
    }
}

/// A new, referenced cell with one reference (the heap's, once
/// armed), owning `callback` and the `argc` values at `args`.
///
/// # Safety
/// `args` is null or a block from `__torajs_libc_malloc` holding
/// `argc` owned values.
pub(crate) unsafe fn alloc(
    callback: u64,
    args: *mut u64,
    argc: u32,
    delay: u64,
    repeat: bool,
) -> *mut Timeout {
    let t = unsafe { malloc(SIZE) } as *mut Timeout;
    let flags = if repeat {
        FLAG_REFED | FLAG_REPEAT
    } else {
        FLAG_REFED
    };
    unsafe {
        t.write(Timeout {
            header: HeapHeader::new(Tag::Timeout),
            when: 0,
            seq: 0,
            delay,
            callback,
            args,
            argc,
            state: DONE,
            flags,
            slot: 0,
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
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
