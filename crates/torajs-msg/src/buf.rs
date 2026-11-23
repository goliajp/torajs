//! A growable byte buffer in arena memory.

use core::alloc::Layout;
use core::ptr::{self, NonNull};

use crate::arena::{AllocError, Arena};

/// Alignment of every block this crate allocates; the message layout
/// keeps its 8-byte fields at 8-byte offsets from the block start.
pub(crate) const ALIGN: usize = 8;

const MIN_CAP: usize = 64;

pub(crate) fn layout(size: usize) -> Layout {
    // the sizes passed here are bounded by `u32` record lengths, `u32`
    // entry counts and caller byte slices, all far below `isize::MAX`
    Layout::from_size_align(size, ALIGN).expect("block size overflows isize")
}

/// Bytes written by the sending thread straight into arena memory,
/// growing by doubling, so a message is never assembled in a thread heap
/// and copied out afterwards.
pub(crate) struct Buf<'a, A: Arena> {
    arena: &'a A,
    ptr: NonNull<u8>,
    len: usize,
    cap: usize,
}

impl<'a, A: Arena> Buf<'a, A> {
    pub(crate) fn new(arena: &'a A, cap: usize) -> Result<Self, AllocError> {
        let cap = cap.max(MIN_CAP);
        // SAFETY: `cap` is non-zero.
        let p = unsafe { arena.alloc(layout(cap)) };
        let ptr = NonNull::new(p).ok_or(AllocError)?;
        Ok(Buf {
            arena,
            ptr,
            len: 0,
            cap,
        })
    }

    pub(crate) fn arena(&self) -> &'a A {
        self.arena
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        // SAFETY: the first `len` bytes are initialized and owned.
        unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }

    pub(crate) fn reserve(&mut self, additional: usize) -> Result<(), AllocError> {
        let need = self.len.checked_add(additional).ok_or(AllocError)?;
        if need <= self.cap {
            return Ok(());
        }
        let new_cap = need.max(self.cap.saturating_mul(2));
        self.resize(new_cap)
    }

    /// Reallocates to exactly `cap` bytes, which is at least `len`.
    pub(crate) fn resize(&mut self, cap: usize) -> Result<(), AllocError> {
        debug_assert!(cap >= self.len && cap > 0);
        if cap == self.cap {
            return Ok(());
        }
        // SAFETY: the block came from this arena with `layout(self.cap)`.
        let p = unsafe { self.arena.realloc(self.ptr.as_ptr(), layout(self.cap), cap) };
        self.ptr = NonNull::new(p).ok_or(AllocError)?;
        self.cap = cap;
        Ok(())
    }

    pub(crate) fn push(&mut self, bytes: &[u8]) -> Result<(), AllocError> {
        self.reserve(bytes.len())?;
        // SAFETY: `reserve` made room for `bytes.len()` bytes past `len`,
        // and `bytes` cannot alias a block this buffer owns exclusively.
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), self.ptr.as_ptr().add(self.len), bytes.len())
        };
        self.len += bytes.len();
        Ok(())
    }

    /// Appends `n` zero bytes.
    pub(crate) fn zeros(&mut self, n: usize) -> Result<(), AllocError> {
        self.reserve(n)?;
        // SAFETY: `reserve` made room for `n` bytes past `len`.
        unsafe { ptr::write_bytes(self.ptr.as_ptr().add(self.len), 0, n) };
        self.len += n;
        Ok(())
    }

    /// Overwrites bytes already written.
    pub(crate) fn patch(&mut self, at: usize, bytes: &[u8]) {
        assert!(at <= self.len && bytes.len() <= self.len - at);
        // SAFETY: the range was checked to lie within the written bytes.
        unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), self.ptr.as_ptr().add(at), bytes.len()) };
    }

    /// Appends `pad` zero bytes and then `bytes`, into capacity already
    /// reserved for both.
    pub(crate) fn fill_reserved(&mut self, pad: usize, bytes: &[u8]) {
        assert!(pad + bytes.len() <= self.cap - self.len);
        // SAFETY: the capacity was checked, and `bytes` lies outside this
        // buffer's block.
        unsafe {
            let end = self.ptr.as_ptr().add(self.len);
            ptr::write_bytes(end, 0, pad);
            ptr::copy_nonoverlapping(bytes.as_ptr(), end.add(pad), bytes.len());
        }
        self.len += pad + bytes.len();
    }

    /// Gives up the block at its current capacity without freeing it.
    pub(crate) fn into_raw(self) -> NonNull<u8> {
        let p = self.ptr;
        core::mem::forget(self);
        p
    }

    /// Gives up the block, shrunk to its written length, without freeing it.
    pub(crate) fn into_exact(mut self) -> Result<(NonNull<u8>, usize), AllocError> {
        let len = self.len.max(1);
        self.resize(len)?;
        let out = (self.ptr, self.cap);
        core::mem::forget(self);
        Ok(out)
    }
}

impl<A: Arena> Drop for Buf<'_, A> {
    fn drop(&mut self) {
        // SAFETY: the block came from this arena with `layout(self.cap)`.
        unsafe { self.arena.dealloc(self.ptr.as_ptr(), layout(self.cap)) };
    }
}
