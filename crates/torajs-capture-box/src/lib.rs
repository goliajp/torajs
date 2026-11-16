//! Refcounted heap box for a binding a closure captures and something
//! writes: every closure that captures it, and the frame that declared
//! it, share the one live binding through the box.
//!
//! ## Layout (16 bytes, [`torajs_abi::capture_box`])
//!
//! ```text
//!   base+0  : universal heap header — refcount u32, Tag::CaptureBox,
//!             payload kind in the flags
//!   base+8  : the value word
//! ```
//!
//! The pointer compiled code threads around (`info.slot`) is the value
//! word's address (`base + 8`), so every read and write of the binding
//! is an access at offset 0 and these helpers step back to the header.
//!
//! ## References
//!
//! The count starts at 1, the declaring frame's stake, released by the
//! frame's scope-exit drop. Each closure construction that captures the
//! box takes one more, released by the env's drop. A suspended async
//! frame holds the declaring frame's stake while it waits.
//!
//! ## In the cycle collector's graph
//!
//! The box is a node: a holder reports an edge to the box, and the box
//! reports one edge to its payload. A release that leaves the count
//! positive offers the box as a candidate root; a box that dies while
//! buffered is left black at rc 0 for the collector's next root walk to
//! free, the same as a closure env. A Copy payload makes the box a leaf
//! that is never offered ([`FLAG_CAPBOX_COPY`]).
//!
//! ## Allocation
//!
//! A box is a 16-byte block of the sized allocator (`__torajs_malloc`
//! / `__torajs_free`). Compiled code that knows a box holds a Copy
//! payload releases it through [`__torajs_capture_box_release_copy`],
//! or, in a loop or a closure env's drop, by itself: it decrements the
//! count and, on zero, hands the block to the same sized free. Every
//! release path therefore frees with that size.

use core::ffi::c_void;

use torajs_abi::capture_box::{BOX_SIZE, KIND_MASK, VALUE_OFF};
use torajs_abi::{COLOR_MASK, FLAG_BUFFERED, FLAG_CAPBOX_ANY, FLAG_CAPBOX_COPY, HeapHeader, Tag};

unsafe extern "C" {
    /// Cross-tier universal heap drop (tag-dispatched, rc-aware):
    /// releases a heap payload.
    fn __torajs_value_drop_heap(p: *mut c_void);
    /// NaN-box-aware release: a cell-shaped value decs its heap cell,
    /// an immediate is a no-op.
    fn __torajs_anyv_rc_dec(v: u64);
    /// Cycle-candidate registration. Gated on FLAG_BUFFERED and on the
    /// box having a walkable payload, so a repeat costs one call and a
    /// few loads.
    fn __torajs_cycle_buffer(p: *mut c_void);
    /// The sized allocator. Compiled code frees a Copy box itself with
    /// the sized free of the same size, so every box comes from here.
    fn __torajs_malloc(size: usize) -> *mut c_void;
    fn __torajs_free(p: *mut c_void, size: usize);
}

// The seam in front of [`__torajs_capture_box_release_held_impl`]: its
// default definition lives in torajs-dispatch, a separate archive
// member, so the link can shadow it in a program none of whose boxes
// can hold a cell. Unit-test binaries carry no dispatch member and
// bridge to the impl.
#[cfg(not(test))]
unsafe extern "C" {
    fn __torajs_capture_box_release_held(base: *mut c_void);
}

#[cfg(test)]
unsafe fn __torajs_capture_box_release_held(base: *mut c_void) {
    unsafe { __torajs_capture_box_release_held_impl(base) }
}

/// The header of the box whose value word is at `slot`.
///
/// # Safety
///
/// `slot` is a value-word pointer from one of the alloc entries.
#[inline(always)]
unsafe fn header(slot: *mut c_void) -> *mut HeapHeader {
    let h = unsafe { slot.cast::<u8>().sub(VALUE_OFF) } as *mut HeapHeader;
    debug_assert_eq!(unsafe { (*h).type_tag }, Tag::CaptureBox as u16);
    h
}

#[inline(always)]
fn alloc_kind(init_value: i64, kind: u16) -> *mut c_void {
    let base = unsafe { __torajs_malloc(BOX_SIZE) } as *mut u8;
    if base.is_null() {
        return core::ptr::null_mut();
    }
    unsafe {
        let mut h = HeapHeader::new(Tag::CaptureBox);
        h.flags = kind;
        (base as *mut HeapHeader).write(h);
        let slot = base.add(VALUE_OFF) as *mut c_void;
        (slot as *mut i64).write(init_value);
        debug_assert_eq!((*header(slot)).flags, kind);
        slot
    }
}

/// Allocate a box whose payload is a heap pointer or null, write
/// `init_value` into its value word, and answer the value word's
/// address. The count starts at 1, the declaring frame's stake.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_capture_box_alloc(init_value: i64) -> *mut c_void {
    alloc_kind(init_value, 0)
}

/// [`__torajs_capture_box_alloc`] for a NaN-boxed `any` payload.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_capture_box_alloc_any(init_value: i64) -> *mut c_void {
    alloc_kind(init_value, FLAG_CAPBOX_ANY)
}

/// [`__torajs_capture_box_alloc`] for a payload the boxing site knows
/// is a Copy scalar: the box stays out of the collector's graph. A box
/// opened before its binding's declaration has run takes this kind too,
/// until [`__torajs_capture_box_retype`] settles it.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_capture_box_alloc_copy(init_value: i64) -> *mut c_void {
    alloc_kind(init_value, FLAG_CAPBOX_COPY)
}

/// Settle the payload kind of a box opened before its binding's
/// declaration ran: `kind` is `0` (heap pointer), [`FLAG_CAPBOX_ANY`]
/// or [`FLAG_CAPBOX_COPY`]. The declaration calls it right before it
/// stores the first value. Until then the box was a Copy box, so
/// whatever a closure wrote into it ahead of the declaration (no
/// run-time TDZ check stops that yet) is overwritten, never released.
///
/// # Safety
///
/// `slot` is a value-word pointer from [`__torajs_capture_box_alloc_copy`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_capture_box_retype(slot: *mut c_void, kind: i64) {
    unsafe {
        let h = header(slot);
        debug_assert_eq!(kind as u16 & !KIND_MASK, 0);
        (*h).flags = ((*h).flags & !KIND_MASK) | kind as u16;
    }
}

/// Take one more reference to the box at `slot`.
///
/// # Safety
///
/// `slot` is null or a value-word pointer from one of the alloc entries.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_capture_box_inc(slot_ptr: *mut c_void) {
    if slot_ptr.is_null() {
        return;
    }
    unsafe { (*header(slot_ptr)).refcount += 1 };
}

/// Release one reference. A Copy box is never offered to the buffer,
/// so its last release frees it at once; any other kind goes on to
/// [`__torajs_capture_box_release_held_impl`] through its seam.
///
/// # Safety
///
/// `h` is the header of a live capture box.
#[inline(always)]
unsafe fn release(h: *mut HeapHeader) {
    unsafe {
        debug_assert_eq!((*h).type_tag, Tag::CaptureBox as u16);
        let rc = (*h).refcount - 1;
        (*h).refcount = rc;
        if (*h).flags & FLAG_CAPBOX_COPY != 0 {
            if rc == 0 {
                __torajs_free(h as *mut c_void, BOX_SIZE);
            }
            return;
        }
        __torajs_capture_box_release_held(h as *mut c_void);
    }
}

/// The rest of a release for a box whose payload can hold a cell, its
/// count already taken down: offer the box to the collector while
/// holders remain; on the last one, release the payload by its kind
/// and free the box, or leave it black at rc 0 for the collector when
/// it sits in the root buffer. The payload goes first: releasing it can
/// run a collect, which clears FLAG_BUFFERED on every candidate it
/// processes, so the bit is read only after. Only this reaches the
/// payload releases and the collector's buffer.
///
/// # Safety
///
/// `base` is the header address of a live capture box that is not a
/// Copy box, its count already decremented.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_capture_box_release_held_impl(base: *mut c_void) {
    let h = base as *mut HeapHeader;
    unsafe {
        debug_assert_eq!((*h).type_tag, Tag::CaptureBox as u16);
        debug_assert_eq!((*h).flags & FLAG_CAPBOX_COPY, 0);
        let flags = (*h).flags;
        if (*h).refcount != 0 {
            // a holder went away while others remain: the box may now
            // sit on a garbage cycle only through its own edges
            __torajs_cycle_buffer(base);
            return;
        }
        let word = (h as *mut u8).add(VALUE_OFF) as *mut u64;
        let payload = *word;
        if payload != 0 {
            if flags & FLAG_CAPBOX_ANY != 0 {
                __torajs_anyv_rc_dec(payload);
            } else {
                __torajs_value_drop_heap(payload as *mut c_void);
            }
        }
        if (*h).flags & FLAG_BUFFERED != 0 {
            // parked: the collector's walk must find no edge left
            *word = 0;
            (*h).flags &= !COLOR_MASK;
            return;
        }
        __torajs_free(h as *mut c_void, BOX_SIZE);
    }
}

/// Release one reference to the box whose value word is at `slot_ptr`,
/// whatever its payload kind: the header's flags tell.
///
/// # Safety
///
/// `slot_ptr` is null or a value-word pointer from one of the alloc
/// entries; a non-zero payload is what the box's kind says it is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_capture_box_drop(slot_ptr: *mut c_void) {
    if slot_ptr.is_null() {
        return;
    }
    unsafe { release(header(slot_ptr)) };
}

/// Release one reference to a box the compiler knows holds a Copy
/// payload: the count's decrement and, on the last one, the sized free.
/// Such a box holds no edge and is never offered to the cycle
/// collector's buffer, so this links none of the payload release.
///
/// # Safety
///
/// `slot_ptr` is null or a value-word pointer from
/// [`__torajs_capture_box_alloc_copy`] whose kind no retype changed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_capture_box_release_copy(slot_ptr: *mut c_void) {
    if slot_ptr.is_null() {
        return;
    }
    unsafe { release_copy(header(slot_ptr)) };
}

/// # Safety
///
/// `h` is the header of a live Copy capture box.
#[inline(always)]
unsafe fn release_copy(h: *mut HeapHeader) {
    unsafe {
        debug_assert_eq!((*h).flags & (KIND_MASK | FLAG_BUFFERED), FLAG_CAPBOX_COPY);
        debug_assert_ne!((*h).refcount, 0);
        let rc = (*h).refcount - 1;
        (*h).refcount = rc;
        if rc == 0 {
            __torajs_free(h as *mut c_void, BOX_SIZE);
        }
    }
}

/// Release one reference to the box whose HEADER is at `base`: the
/// universal drop's arm for the tag, reached from the collector (a
/// swept box handed its own destructor, a collected async frame
/// releasing the box it held), never from compiled code.
///
/// # Safety
///
/// `base` is the header address of a live capture box.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_capture_box_release(base: *mut c_void) {
    let h = base as *mut HeapHeader;
    debug_assert_eq!(unsafe { (*h).type_tag }, Tag::CaptureBox as u16);
    unsafe { release(h) };
}

#[cfg(test)]
mod tests;
