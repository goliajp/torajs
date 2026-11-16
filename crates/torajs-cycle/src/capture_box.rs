//! `Tag::CaptureBox` for the trial-deletion walk.
//!
//! A capture box is the cell a binding lives in once a closure captures
//! it and something writes it (torajs-capture-box). Every holder — the
//! declaring frame, each env that captured it, a suspended async frame
//! — owns one reference, so the box is a node like any other: a holder
//! reports an edge to the box (`slot_addr` the holder's own word, so a
//! clear cuts that edge), and the box reports one edge, to its payload.
//!
//! ```text
//!   +0  universal heap header (payload kind in the flags)
//!   +8  value word — slot 0
//! ```
//!
//! A Copy payload holds no edge and the box is a leaf. An `any` payload
//! is a NaN-box, so an immediate is no child. A heap payload is a cell
//! pointer or null.

use core::ffi::c_void;

use torajs_abi::capture_box::{BOX_ALIGN, BOX_SIZE, KIND_MASK, VALUE_OFF};
use torajs_abi::{FLAG_CAPBOX_ANY, FLAG_CAPBOX_COPY};

use crate::layout::{HeapHeader, nan_box_is_cell_like};

/// `torajs_abi::Tag::CaptureBox`.
pub const TAG_CAPTURE_BOX: u16 = torajs_abi::Tag::CaptureBox as u16;

/// The cell the value word holds, or NULL when it holds a scalar, an
/// immediate or null.
///
/// # Safety
/// `p` is a live capture box.
#[inline]
pub unsafe fn box_child(p: *mut c_void) -> *mut c_void {
    let flags = unsafe { (*(p as *const HeapHeader)).flags };
    let v = unsafe { *(value_word(p) as *const u64) } as *mut c_void;
    match flags & KIND_MASK {
        FLAG_CAPBOX_COPY => core::ptr::null_mut(),
        FLAG_CAPBOX_ANY if !nan_box_is_cell_like(v) => core::ptr::null_mut(),
        _ => v,
    }
}

/// True when `p` is a capture box whose value word holds a cell.
///
/// # Safety
/// `p` is NULL or a live heap cell with a valid `HeapHeader`.
#[inline]
pub unsafe fn is_visitable_box(p: *mut c_void) -> bool {
    !p.is_null()
        && unsafe { (*(p as *const HeapHeader)).type_tag } == TAG_CAPTURE_BOX
        && !unsafe { box_child(p) }.is_null()
}

/// Zero the value word — `collect_white`'s first-sweep edge break. Zero
/// is no cell to the walk and none to the box's own release, so the
/// destructor `defer` pass B hands the corpse skips it.
///
/// # Safety
/// `p` is a live capture box.
#[inline]
pub unsafe fn box_slot_clear(p: *mut c_void) {
    unsafe { *value_word(p) = 0 };
}

/// Free a box whose last reference went while it sat in the root
/// buffer (its release left it black at rc 0).
///
/// # Safety
/// `p` is such a parked box.
pub(crate) unsafe fn free_parked_box(p: *mut c_void) {
    // allocated through the global allocator by torajs-capture-box
    let layout = unsafe { std::alloc::Layout::from_size_align_unchecked(BOX_SIZE, BOX_ALIGN) };
    unsafe { std::alloc::dealloc(p as *mut u8, layout) };
}

#[inline]
unsafe fn value_word(p: *mut c_void) -> *mut u64 {
    unsafe { (p as *mut u8).add(VALUE_OFF) as *mut u64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(flags: u16, v: u64) -> [u64; 2] {
        [(flags as u64) << 48 | (TAG_CAPTURE_BOX as u64) << 32 | 1, v]
    }

    fn child(c: &mut [u64; 2]) -> *mut c_void {
        unsafe { box_child(c.as_mut_ptr() as *mut c_void) }
    }

    #[test]
    fn the_child_follows_the_payload_kind() {
        assert_eq!(child(&mut cell(0, 0x1000)) as u64, 0x1000);
        assert!(child(&mut cell(0, 0)).is_null());
        assert_eq!(child(&mut cell(FLAG_CAPBOX_ANY, 0x1000)) as u64, 0x1000);
        // an int32 immediate and undefined are no cells
        assert!(child(&mut cell(FLAG_CAPBOX_ANY, 0xFFFE_0000_0000_0004)).is_null());
        assert!(child(&mut cell(FLAG_CAPBOX_ANY, 0x0A)).is_null());
        // a small integer in a Copy box would pass the cell test
        assert!(child(&mut cell(FLAG_CAPBOX_COPY, 0x1000)).is_null());
    }

    #[test]
    fn only_a_box_holding_a_cell_is_visitable() {
        let mut c = cell(0, 0x1000);
        let p = c.as_mut_ptr() as *mut c_void;
        assert!(unsafe { is_visitable_box(p) });
        unsafe { box_slot_clear(p) };
        assert!(!unsafe { is_visitable_box(p) });
        assert!(!unsafe { is_visitable_box(core::ptr::null_mut()) });
        let mut other = [(torajs_abi::Tag::Proxy as u64) << 32 | 1, 0x1000];
        assert!(!unsafe { is_visitable_box(other.as_mut_ptr() as *mut c_void) });
    }
}
