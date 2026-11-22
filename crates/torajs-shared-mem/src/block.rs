//! A shared data block: one anonymous mapping holding a 64-byte header
//! and then the data, with an atomic reference count. A growable block
//! reserves address space for its maximum length up front and grows in
//! place, so its data never moves.

use core::marker::PhantomData;
use core::ptr::NonNull;
use core::sync::atomic::{AtomicU64, Ordering, fence};

use crate::bytes::SharedBytes;
use crate::sys;

/// Commit granularity: a multiple of the 4 KiB, 16 KiB and 64 KiB page
/// sizes, so a boundary rounded to it is a page boundary on all of them.
const GRANULE: u64 = 65536;

/// Bytes before the data. The data starts on its own cache line, away
/// from the count and length that are hit atomically.
const HEADER: u64 = 64;

#[repr(C, align(64))]
struct Header {
    refs: AtomicU64,
    byte_len: AtomicU64,
    /// Equals the creation length when the block cannot grow.
    max_byte_len: u64,
    /// Bytes of the whole mapping, for unmapping it.
    reserved: u64,
    growable: bool,
}

const _: () = assert!(size_of::<Header>() as u64 == HEADER);

/// The mapping could not be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllocError;

/// Why [`BlockRef::grow`] refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrowError {
    /// The new length is below the current one.
    Shrink,
    /// The new length is above the maximum.
    AboveMax,
    /// The pages could not be committed.
    Commit,
}

/// An owning handle: holds one count of the block. `Clone` adds a
/// count, `Drop` removes one and unmaps the block with the last.
pub struct SharedBlock {
    hdr: NonNull<Header>,
}

// SAFETY: the header is touched only through atomics or fields fixed at
// creation, and the data only through `SharedBytes`
unsafe impl Send for SharedBlock {}
unsafe impl Sync for SharedBlock {}

fn mapping_len(data: u64) -> Option<usize> {
    let total = HEADER.checked_add(data)?;
    let rounded = total.checked_next_multiple_of(GRANULE)?;
    usize::try_from(rounded).ok()
}

impl SharedBlock {
    /// A zero-filled block of `len` bytes; growable up to `max` when
    /// `max` is `Some`. The caller has already rejected `len > max`.
    pub fn new(len: u64, max: Option<u64>) -> Result<SharedBlock, AllocError> {
        debug_assert!(max.is_none_or(|m| len <= m));
        let (base, reserved) = match max {
            None => {
                let reserved = mapping_len(len).ok_or(AllocError)?;
                (sys::map_rw(reserved).ok_or(AllocError)?, reserved)
            }
            Some(m) => {
                let reserved = mapping_len(m).ok_or(AllocError)?;
                let committed = mapping_len(len).ok_or(AllocError)?;
                let base = sys::reserve(reserved).ok_or(AllocError)?;
                if !unsafe { sys::commit(base, committed) } {
                    unsafe { sys::unmap(base, reserved) };
                    return Err(AllocError);
                }
                (base, reserved)
            }
        };
        let hdr = base as *mut Header;
        unsafe {
            hdr.write(Header {
                refs: AtomicU64::new(1),
                byte_len: AtomicU64::new(len),
                max_byte_len: max.unwrap_or(len),
                reserved: reserved as u64,
                growable: max.is_some(),
            })
        };
        Ok(SharedBlock {
            // a successful mmap never returns null
            hdr: unsafe { NonNull::new_unchecked(hdr) },
        })
    }

    /// Gives up the handle without dropping its count.
    #[inline]
    pub fn into_raw(self) -> *mut u8 {
        let p = self.hdr.as_ptr() as *mut u8;
        core::mem::forget(self);
        p
    }

    /// Takes back a handle given up by [`SharedBlock::into_raw`].
    ///
    /// # Safety
    ///
    /// `p` came from `into_raw` and its count has not been taken back.
    #[inline]
    pub unsafe fn from_raw(p: *mut u8) -> SharedBlock {
        SharedBlock {
            hdr: unsafe { NonNull::new_unchecked(p as *mut Header) },
        }
    }

    /// Borrows the block behind a raw handle without touching the count.
    ///
    /// # Safety
    ///
    /// `p` came from `into_raw`, and some handle keeps the count above
    /// zero for `'a`.
    #[inline]
    pub unsafe fn borrow_raw<'a>(p: *mut u8) -> BlockRef<'a> {
        BlockRef {
            hdr: unsafe { NonNull::new_unchecked(p as *mut Header) },
            _block: PhantomData,
        }
    }

    /// Borrows the block.
    #[inline]
    pub fn as_ref(&self) -> BlockRef<'_> {
        BlockRef {
            hdr: self.hdr,
            _block: PhantomData,
        }
    }
}

impl Clone for SharedBlock {
    #[inline]
    fn clone(&self) -> SharedBlock {
        unsafe { self.hdr.as_ref() }
            .refs
            .fetch_add(1, Ordering::Relaxed);
        SharedBlock { hdr: self.hdr }
    }
}

impl Drop for SharedBlock {
    fn drop(&mut self) {
        let hdr = unsafe { self.hdr.as_ref() };
        if hdr.refs.fetch_sub(1, Ordering::Release) != 1 {
            return;
        }
        // every other holder's writes happen before the unmap
        fence(Ordering::Acquire);
        // a waiter on the list is always backed by a count
        #[cfg(debug_assertions)]
        debug_assert!(crate::waitlist::no_waiters_for(self.hdr.as_ptr() as usize));
        let reserved = hdr.reserved as usize;
        unsafe { sys::unmap(self.hdr.as_ptr() as *mut u8, reserved) };
        #[cfg(test)]
        tests::RELEASED.with(|c| c.set(c.get() + 1));
    }
}

/// A borrowed block: `Copy`, and does not touch the count.
#[derive(Clone, Copy, Debug)]
pub struct BlockRef<'a> {
    hdr: NonNull<Header>,
    _block: PhantomData<&'a SharedBlock>,
}

// SAFETY: as for `SharedBlock`
unsafe impl Send for BlockRef<'_> {}
unsafe impl Sync for BlockRef<'_> {}

impl<'a> BlockRef<'a> {
    #[inline]
    fn header(self) -> &'a Header {
        unsafe { self.hdr.as_ref() }
    }

    /// The header's address: the block's identity while it lives.
    #[inline]
    pub(crate) fn addr(self) -> usize {
        self.hdr.as_ptr() as usize
    }

    /// The length as `length` and `byteLength` read it: a synchronizing
    /// read.
    #[inline]
    pub fn byte_len(self) -> u64 {
        self.header().byte_len.load(Ordering::SeqCst)
    }

    /// The length for an element access's bounds check, which is not a
    /// synchronizing operation.
    #[inline]
    pub fn byte_len_unordered(self) -> u64 {
        self.header().byte_len.load(Ordering::Relaxed)
    }

    /// The maximum length of a growable block.
    #[inline]
    pub fn max_byte_len(self) -> Option<u64> {
        let h = self.header();
        h.growable.then_some(h.max_byte_len)
    }

    /// Grows the block in place to `new_len` bytes.
    #[inline]
    pub fn grow(self, new_len: u64) -> Result<(), GrowError> {
        self.grow_with(new_len, |base, len| unsafe { sys::commit(base, len) })
    }

    fn grow_with(
        self,
        new_len: u64,
        commit: impl Fn(*mut u8, usize) -> bool,
    ) -> Result<(), GrowError> {
        let h = self.header();
        loop {
            let cur = h.byte_len.load(Ordering::SeqCst);
            if new_len == cur {
                return Ok(());
            }
            if new_len < cur {
                return Err(GrowError::Shrink);
            }
            if new_len > h.max_byte_len {
                return Err(GrowError::AboveMax);
            }
            // within the reservation, so the rounding cannot overflow;
            // committing before the length is published means no thread
            // can index a page that is not yet writable
            let committed = mapping_len(new_len).ok_or(GrowError::Commit)?;
            if !commit(self.hdr.as_ptr() as *mut u8, committed) {
                return Err(GrowError::Commit);
            }
            if h.byte_len
                .compare_exchange(cur, new_len, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                return Ok(());
            }
        }
    }

    /// The data as of now. A block never shrinks, so the length read
    /// here stays a valid bound for the borrow.
    #[inline]
    pub fn bytes(self) -> SharedBytes<'a> {
        let len = self.byte_len_unordered() as usize;
        let data = unsafe { self.hdr.cast::<u8>().add(HEADER as usize) };
        unsafe { SharedBytes::from_raw_parts(data, len) }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::width::Width;
    use std::cell::Cell;
    use std::thread;
    use std::vec::Vec;

    std::thread_local! {
        /// Blocks unmapped by this thread.
        pub(crate) static RELEASED: Cell<usize> = const { Cell::new(0) };
    }

    fn released() -> usize {
        RELEASED.with(|c| c.get())
    }

    fn all_zero(b: BlockRef<'_>) -> bool {
        let bytes = b.bytes();
        let mut out = std::vec![0xFFu8; bytes.len()];
        unsafe { bytes.copy_out(0, &mut out, Width::W1) };
        out.iter().all(|&x| x == 0)
    }

    #[test]
    fn fixed_blocks_start_zeroed_and_aligned() {
        for len in [0u64, 1, 65536 - 64, 65536] {
            let b = SharedBlock::new(len, None).unwrap();
            let r = b.as_ref();
            assert_eq!(r.byte_len(), len);
            assert_eq!(r.byte_len_unordered(), len);
            assert_eq!(r.max_byte_len(), None);
            assert_eq!(r.bytes().len() as u64, len);
            assert_eq!(r.bytes().at(0) as usize % 64, 0);
            assert!(all_zero(r));
        }
    }

    #[test]
    fn growable_block_grows_in_place() {
        let b = SharedBlock::new(8, Some(1 << 20)).unwrap();
        let r = b.as_ref();
        assert_eq!(r.max_byte_len(), Some(1 << 20));
        let data = r.bytes().at(0);
        unsafe { r.bytes().store(0, Width::W8, u64::MAX) };
        assert_eq!(r.grow(8), Ok(()));
        assert_eq!(r.grow(4), Err(GrowError::Shrink));
        assert_eq!(r.grow((1 << 20) + 1), Err(GrowError::AboveMax));
        assert_eq!(r.grow(1 << 20), Ok(()));
        assert_eq!(r.byte_len(), 1 << 20);
        assert_eq!(r.bytes().at(0), data);
        let bytes = r.bytes();
        assert_eq!(unsafe { bytes.load(0, Width::W8) }, u64::MAX);
        let mut rest = std::vec![0xFFu8; (1 << 20) - 8];
        unsafe { bytes.copy_out(8, &mut rest, Width::W1) };
        assert!(rest.iter().all(|&x| x == 0));
    }

    #[test]
    fn failed_commit_leaves_the_length() {
        let b = SharedBlock::new(8, Some(1 << 20)).unwrap();
        let r = b.as_ref();
        assert_eq!(r.grow_with(1 << 19, |_, _| false), Err(GrowError::Commit));
        assert_eq!(r.byte_len(), 8);
    }

    #[test]
    fn oversized_reservation_fails() {
        assert_eq!(SharedBlock::new(0, Some(1 << 50)).err(), Some(AllocError));
        assert_eq!(SharedBlock::new(0, Some(u64::MAX)).err(), Some(AllocError));
        assert_eq!(SharedBlock::new(u64::MAX - 8, None).err(), Some(AllocError));
    }

    #[test]
    fn four_gib_reservation_grows_fully() {
        let b = SharedBlock::new(0, Some(1 << 32)).unwrap();
        let r = b.as_ref();
        assert_eq!(r.grow(1 << 32), Ok(()));
        let bytes = r.bytes();
        unsafe { bytes.store((1 << 32) - 1, Width::W1, 0x7E) };
        assert_eq!(unsafe { bytes.load((1 << 32) - 1, Width::W1) }, 0x7E);
    }

    #[test]
    fn racing_grows_end_at_the_largest() {
        let b = SharedBlock::new(0, Some(1 << 22)).unwrap();
        let hs: Vec<_> = (1..=8u64)
            .map(|i| {
                let b = b.clone();
                thread::spawn(move || b.as_ref().grow(i * 65536 + i))
            })
            .collect();
        for h in hs {
            let r = h.join().unwrap();
            assert!(r == Ok(()) || r == Err(GrowError::Shrink), "{r:?}");
        }
        assert_eq!(b.as_ref().byte_len(), 8 * 65536 + 8);
        assert!(all_zero(b.as_ref()));
    }

    #[test]
    fn last_drop_unmaps_exactly_once() {
        let before = released();
        let b = SharedBlock::new(64, None).unwrap();
        let hs: Vec<_> = (0..8)
            .map(|_| {
                let b = b.clone();
                thread::spawn(move || {
                    for _ in 0..100_000 {
                        drop(b.clone());
                    }
                })
            })
            .collect();
        for h in hs {
            h.join().unwrap();
        }
        assert_eq!(released(), before);
        drop(b);
        assert_eq!(released(), before + 1);
    }

    #[test]
    fn raw_round_trip_keeps_the_count() {
        let before = released();
        let b = SharedBlock::new(16, None).unwrap();
        let p = b.into_raw();
        let r = unsafe { SharedBlock::borrow_raw(p) };
        assert_eq!(r.byte_len(), 16);
        assert_eq!(released(), before);
        drop(unsafe { SharedBlock::from_raw(p) });
        assert_eq!(released(), before + 1);
    }
}
