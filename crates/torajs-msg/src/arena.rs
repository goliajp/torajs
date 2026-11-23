//! The allocation interface every structure of this crate goes through.

use core::alloc::Layout;
use core::ptr;

/// Memory that outlives the thread which allocated it.
///
/// Messages and inboxes are reached from more than one thread, so they
/// must not live in any one thread's heap. The caller decides where they
/// do live; this crate only ever allocates and frees through this trait,
/// and frees every block through the same arena that allocated it.
///
/// A block may be freed on a different thread from the one that
/// allocated it. To share an arena between threads the implementing type
/// must be [`Sync`]; a single-threaded implementation need not be.
///
/// # Safety
///
/// Implementations follow the contract of [`core::alloc::GlobalAlloc`]:
/// a non-null pointer returned by `alloc` or `realloc` is valid for the
/// requested size and alignment until it is passed to `dealloc` or
/// `realloc`, and no two live blocks overlap.
pub unsafe trait Arena {
    /// Allocates a block, or returns null when the arena is exhausted.
    ///
    /// # Safety
    ///
    /// `layout` has a non-zero size.
    unsafe fn alloc(&self, layout: Layout) -> *mut u8;

    /// Frees a block.
    ///
    /// # Safety
    ///
    /// `ptr` was returned by this arena for `layout` and is not used
    /// afterwards.
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout);

    /// Resizes a block, keeping the first `min(old, new)` bytes, or
    /// returns null and leaves the block untouched.
    ///
    /// # Safety
    ///
    /// `ptr` was returned by this arena for `layout`, and `new_size` is
    /// non-zero and, rounded up to `layout.align()`, does not overflow
    /// `isize`.
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller guarantees the size is valid for the alignment.
        let new_layout = unsafe { Layout::from_size_align_unchecked(new_size, layout.align()) };
        // SAFETY: `new_size` is non-zero.
        let new = unsafe { self.alloc(new_layout) };
        if !new.is_null() {
            // SAFETY: both blocks are valid for the copied length and
            // distinct, since the old one is still live.
            unsafe { ptr::copy_nonoverlapping(ptr, new, layout.size().min(new_size)) };
            // SAFETY: `ptr` came from this arena for `layout`.
            unsafe { self.dealloc(ptr, layout) };
        }
        new
    }
}

/// The arena could not provide a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllocError;

impl core::fmt::Display for AllocError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("the arena could not provide a block")
    }
}
