//! SharedArrayBuffer cells (ES2024 25.2): a heap cell
//! `{ header:8 | block:8 | props:8 }` that holds one count of a shared
//! data block.
//!
//! Each thread that can reach a buffer has its own cell; the cells of
//! one buffer share the block. The cell caches nothing: the length, the
//! maximum and whether the buffer can grow are read from the block on
//! every access, so a grow through one cell is seen through all of
//! them. A growable block reserves its maximum up front and grows in
//! place, so its data never moves.
//!
//! The kernels take values the caller has already converted and
//! clamped (lengths are non-negative, a slice range lies inside the
//! buffer); argument conversion, brand checks and throwing belong to
//! the entry points.

#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use core::alloc::Layout;
use core::ffi::c_void;

use torajs_abi::tag::TAG_SHARED_ARRAY_BUFFER;
use torajs_abi::{HEADER_TAG_OFF, HeapHeader};
use torajs_shared_mem::{BlockRef, SharedBlock, SharedSpan, Width, copy_shared};

const BLOCK_OFF: usize = 8;
/// The property bag; null until the first own-property write.
const PROPS_OFF: usize = 16;
const CELL_SIZE: usize = PROPS_OFF + 8;

/// The `max` of a buffer made without `maxByteLength`.
pub const NOT_GROWABLE: i64 = -1;

/// Why [`grow`] refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrowFault {
    /// The buffer is not growable (a TypeError).
    NotGrowable,
    /// The new length is below the current one, above the maximum, or
    /// could not be committed (a RangeError).
    Range,
}

fn cell_layout() -> Layout {
    // a constant size and alignment that are always valid
    unsafe { Layout::from_size_align_unchecked(CELL_SIZE, 8) }
}

/// A zero-filled buffer of `len` bytes, growable up to `max` unless
/// `max` is [`NOT_GROWABLE`]. The caller has already rejected a
/// negative length and `len > max`. Answers null when the block cannot
/// be mapped.
pub fn allocate(len: i64, max: i64) -> *mut c_void {
    debug_assert!(len >= 0 && (max == NOT_GROWABLE || len <= max));
    let max = (max != NOT_GROWABLE).then_some(max as u64);
    match SharedBlock::new(len as u64, max) {
        Ok(block) => adopt(block),
        Err(_) => core::ptr::null_mut(),
    }
}

/// A new cell holding `block`'s count; the one writer of
/// [`TAG_SHARED_ARRAY_BUFFER`]. Answers null, dropping the count, when
/// the cell cannot be allocated.
pub fn adopt(block: SharedBlock) -> *mut c_void {
    unsafe {
        let cell = std::alloc::alloc_zeroed(cell_layout());
        if cell.is_null() {
            return core::ptr::null_mut();
        }
        *(cell as *mut u32) = 1;
        *(cell.add(HEADER_TAG_OFF) as *mut u16) = TAG_SHARED_ARRAY_BUFFER;
        *(cell.add(BLOCK_OFF) as *mut *mut u8) = block.into_raw();
        cell as *mut c_void
    }
}

/// Whether `cell` is a SharedArrayBuffer cell.
///
/// # Safety
///
/// `cell` points to a live heap header.
pub unsafe fn is_sharedarraybuffer(cell: *mut c_void) -> bool {
    unsafe { (*(cell as *const HeapHeader)).type_tag == TAG_SHARED_ARRAY_BUFFER }
}

/// The cell's block.
///
/// # Safety
///
/// `cell` is a live SharedArrayBuffer cell and outlives `'a`.
#[inline]
pub unsafe fn block_of<'a>(cell: *mut c_void) -> BlockRef<'a> {
    unsafe { SharedBlock::borrow_raw(*((cell as *mut u8).add(BLOCK_OFF) as *const *mut u8)) }
}

/// `byteLength`: a synchronizing read of the block's length.
///
/// # Safety
///
/// As for [`block_of`].
pub unsafe fn byte_len(cell: *mut c_void) -> i64 {
    unsafe { block_of(cell) }.byte_len() as i64
}

/// `growable`.
///
/// # Safety
///
/// As for [`block_of`].
pub unsafe fn growable(cell: *mut c_void) -> bool {
    unsafe { block_of(cell) }.max_byte_len().is_some()
}

/// `maxByteLength`: the maximum of a growable buffer, otherwise the
/// length.
///
/// # Safety
///
/// As for [`block_of`].
pub unsafe fn max_byte_len(cell: *mut c_void) -> i64 {
    let b = unsafe { block_of(cell) };
    match b.max_byte_len() {
        Some(m) => m as i64,
        None => b.byte_len() as i64,
    }
}

/// `grow(newLength)` once `newLength` is converted: a buffer that
/// cannot grow refuses whatever the length.
///
/// # Safety
///
/// As for [`block_of`]; `new_len` is non-negative.
pub unsafe fn grow(cell: *mut c_void, new_len: i64) -> Result<(), GrowFault> {
    debug_assert!(new_len >= 0);
    let b = unsafe { block_of(cell) };
    if b.max_byte_len().is_none() {
        return Err(GrowFault::NotGrowable);
    }
    b.grow(new_len as u64).map_err(|_| GrowFault::Range)
}

/// `slice` over the clamped range `[first, first + new_len)`: a new
/// buffer that cannot grow, holding a copy of those bytes. Answers null
/// when the new block cannot be mapped.
///
/// # Safety
///
/// As for [`block_of`]; `first` and `new_len` are non-negative and
/// `first + new_len` is at most the current length.
pub unsafe fn slice(cell: *mut c_void, first: i64, new_len: i64) -> *mut c_void {
    debug_assert!(first >= 0 && new_len >= 0);
    let src = unsafe { block_of(cell) };
    let Ok(dst) = SharedBlock::new(new_len as u64, None) else {
        return core::ptr::null_mut();
    };
    unsafe {
        copy_shared(
            src.bytes(),
            first as usize,
            dst.as_ref().bytes(),
            0,
            new_len as usize,
            Width::W1,
        )
    };
    adopt(dst)
}

/// The cell's bytes as of now, for a view over the buffer.
///
/// # Safety
///
/// As for [`block_of`].
pub unsafe fn shared_span<'a>(cell: *mut c_void) -> SharedSpan<'a> {
    let bytes = unsafe { block_of::<'a>(cell) }.bytes();
    SharedSpan {
        bytes,
        len: bytes.len() as i64,
    }
}

/// Drops one reference to the cell; the last one gives back the
/// block's count and frees the cell. A SharedArrayBuffer cell never
/// enters the cycle collector's candidate buffer (nothing hands it to
/// the collector), so there is nothing to unbuffer before the free.
///
/// # Safety
///
/// `cell` is a live SharedArrayBuffer cell the caller holds a
/// reference to, which it gives up.
pub unsafe fn release(cell: *mut c_void) {
    unsafe {
        if torajs_rc::__torajs_rc_dec(cell) == 0 {
            return;
        }
        let p = cell as *mut u8;
        drop(SharedBlock::from_raw(*(p.add(BLOCK_OFF) as *const *mut u8)));
        std::alloc::dealloc(p, cell_layout());
    }
}

#[cfg(test)]
mod tests;
