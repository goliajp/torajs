//! The class-touched table: which classes' prototypes a user write has
//! reached since the classes were wired.
//!
//! A typed `c.m()` calls the body class `C` declared, and the any
//! lane's struct arm answers a class method off the class's method
//! table, both without the §10.1.8.1 [[Get]] walk over `C.prototype`.
//! That answer is the walk's only while no user write has changed a
//! prototype on the instance's chain. torajs-meta's
//! `__torajs_class_watch_note` raises a class's bit here on the first
//! user write to a watched prototype (`DYNOBJ_HDR_FLAG_CLASS_WATCH`);
//! readers test their class's slot and take the [[Get]] walk once its
//! bit is raised. A bit is never cleared, so a raised bit only sends a
//! reader the long way.
//!
//! The table is exported under a C name so that user code reads a slot
//! inline (`GlobalRef` + `Load`) with the class tag as a constant
//! offset. Written with a relaxed `fetch_or` and read with a plain
//! load: no data is published with a bit.
//!
//! The report itself rides on the builtin-prototype own-write note: a
//! watched object's address enters the user note's filter
//! ([`crate::builtin_proto::note_watched`]), so an ordinary dynobj
//! write pays nothing beyond the filter test it already made, and only
//! the note's rare half reads the watch bit.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use torajs_abi::HEADER_FLAGS_OFF;
use torajs_abi::dynobj::{CLASS_TOUCHED_ANY, CLASS_TOUCHED_LEN, DYNOBJ_HDR_FLAG_CLASS_WATCH};

/// One slot per class tag below [`CLASS_TOUCHED_ANY`]; that last slot
/// carries every bit any slot carries.
#[unsafe(export_name = "__torajs_class_touched")]
pub static CLASS_TOUCHED: [AtomicU32; CLASS_TOUCHED_LEN] =
    [const { AtomicU32::new(0) }; CLASS_TOUCHED_LEN];

/// torajs-meta's `__torajs_class_watch_note(obj)` (the first user write
/// reached watched class object `obj`: raise its classes' bits, clear
/// its watch bit), stored by the first [`__torajs_class_watch_arm`];
/// 0 until then.
static WATCH_NOTE: AtomicUsize = AtomicUsize::new(0);

/// The bits of the slot class tag `tag` reads.
#[inline(always)]
pub fn class_touched(tag: u32) -> u32 {
    let slot = (tag as usize).min(CLASS_TOUCHED_ANY);
    CLASS_TOUCHED[slot].load(Ordering::Relaxed)
}

/// Watch dynobj `cell`: raise its `DYNOBJ_HDR_FLAG_CLASS_WATCH` and send
/// its user writes from here on to `note` (torajs-meta's
/// `__torajs_class_watch_note`).
///
/// # Safety
/// `cell` is a live dynobj cell; `note` is the address of an
/// `unsafe extern "C" fn(*mut c_void)`; runs on the JS thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_class_watch_arm(cell: *mut c_void, note: usize) {
    WATCH_NOTE.store(note, Ordering::Relaxed);
    crate::builtin_proto::note_watched(cell as usize);
    let flags = unsafe { cell.cast::<u8>().add(HEADER_FLAGS_OFF).cast::<u16>() };
    unsafe { *flags |= DYNOBJ_HDR_FLAG_CLASS_WATCH };
}

/// Report `obj` to the watch note when it is a watched class object
/// (the user note's rare half, before the write changes it).
///
/// # Safety
/// `obj` is a live dynobj cell; runs on the JS thread.
pub(crate) unsafe fn report_if_watched(obj: *mut c_void) {
    let flags = unsafe { obj.cast::<u8>().add(HEADER_FLAGS_OFF).cast::<u16>().read() };
    if flags & DYNOBJ_HDR_FLAG_CLASS_WATCH == 0 {
        return;
    }
    let note = WATCH_NOTE.load(Ordering::Relaxed);
    debug_assert_ne!(note, 0, "a watched cell before the note was stored");
    // SAFETY: only `__torajs_class_watch_arm` stores here, and only the
    // address of that `extern "C" fn(*mut c_void)`
    let note: unsafe extern "C" fn(*mut c_void) = unsafe { core::mem::transmute(note) };
    unsafe { note(obj) }
}
