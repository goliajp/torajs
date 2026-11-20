//! The `Timeout` cell (`Tag::Timeout`, layout in `torajs_abi::timeout`):
//! what `setTimeout` and `setInterval` answer and `clearTimeout` /
//! `clearInterval` take, and, flagged an immediate, what `setImmediate`
//! answers and `clearImmediate` takes.
//!
//! The cell owns its callback and arguments only while it is armed or
//! running, and the timer heap (an immediate: the immediate queue)
//! holds one reference to it for exactly that span. A cleared
//! immediate stays in the queue owning nothing until its turn comes. A program's own references can therefore never be the
//! last while the cell owns anything, so the universal drop's leaf arm
//! (rc-dec, then free the block) and the collector's leaf treatment are
//! right for it: neither needs a Timeout arm, and a program that sets
//! no timer links nothing of this crate through them.

use core::ffi::c_void;
use core::mem::offset_of;
use std::sync::atomic::{AtomicU32, Ordering};

use torajs_abi::timeout::{FLAG_IMMEDIATE, FLAG_REFED, FLAG_REPEAT, FLAGS_OFF, ID_OFF, SIZE};
use torajs_abi::{HeapHeader, Tag};

unsafe extern "C" {
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(size: usize) -> *mut c_void;
}

/// Armed: in the heap (an immediate: queued), holding its reference.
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
    /// The owned arguments: with `argc` 1 the AnyValue itself, with
    /// `argc` 2 or more a block of `argc` AnyValues; unused at 0.
    pub(crate) args: u64,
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

    pub(crate) fn immediate(&self) -> bool {
        self.flags & FLAG_IMMEDIATE != 0
    }

    /// Whether it still owns its callback (armed or running).
    pub(crate) fn live(&self) -> bool {
        !matches!(self.state, DONE | FIRED)
    }
}

/// What a new cell is: a timeout, an interval or an immediate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Timeout,
    Interval,
    Immediate,
}

/// A new, referenced cell of `kind` with one reference (the heap's or
/// the queue's, once armed), owning `callback` and the `argc` values
/// `args` holds.
///
/// # Safety
/// `args` is as [`Timeout::args`] describes for `argc`, the block (if
/// any) from `__torajs_libc_malloc`.
pub(crate) unsafe fn alloc(
    callback: u64,
    args: u64,
    argc: u32,
    delay: u64,
    kind: Kind,
) -> *mut Timeout {
    let t = unsafe { malloc(SIZE) } as *mut Timeout;
    let flags = FLAG_REFED
        | match kind {
            Kind::Timeout => 0,
            Kind::Interval => FLAG_REPEAT,
            Kind::Immediate => FLAG_IMMEDIATE,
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

/// The Timeout cell `v` boxes, an immediate included, or None.
pub(crate) fn from_any(v: u64) -> Option<*mut Timeout> {
    if !torajs_abi::nanbox::is_cell(v) {
        return None;
    }
    let t = v as *mut Timeout;
    // SAFETY: a cell box points at a live heap block
    (unsafe { (*t).header.type_tag } == Tag::Timeout as u16).then_some(t)
}
