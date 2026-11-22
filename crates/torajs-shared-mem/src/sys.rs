//! The system calls this crate makes: anonymous mappings for blocks,
//! committing reserved pages, and the kernel's compare-and-wait pair.

use core::sync::atomic::AtomicU32;

use torajs_syscall::sysno::{
    MAP_ANON, MAP_PRIVATE, PROT_NONE, PROT_READ, PROT_WRITE, SYS_MMAP, SYS_ULOCK_WAIT,
    SYS_ULOCK_WAKE, UL_COMPARE_AND_WAIT,
};
use torajs_syscall::{mmap_anon_rw, munmap, syscall3, syscall6};

/// `mprotect(void *addr, size_t len, int prot) -> int`.
const SYS_MPROTECT: u32 = 74;

/// A fresh zero-filled read-write mapping of `len` bytes.
#[inline]
pub(crate) fn map_rw(len: usize) -> Option<*mut u8> {
    mmap_anon_rw(len).ok()
}

/// `len` bytes of address space with no access; [`commit`] makes a
/// prefix of it usable.
#[inline]
pub(crate) fn reserve(len: usize) -> Option<*mut u8> {
    let raw = unsafe {
        syscall6(
            SYS_MMAP,
            0,
            len as i64,
            PROT_NONE as i64,
            (MAP_PRIVATE | MAP_ANON) as i64,
            -1,
            0,
        )
    };
    (raw >= 0).then_some(raw as *mut u8)
}

/// Makes `base..base + len` readable and writable. Pages already
/// committed stay as they are, so a repeated or racing commit is
/// harmless.
///
/// # Safety
///
/// The range lies inside a mapping made by [`reserve`].
#[inline]
pub(crate) unsafe fn commit(base: *mut u8, len: usize) -> bool {
    let raw = unsafe {
        syscall3(
            SYS_MPROTECT,
            base as i64,
            len as i64,
            (PROT_READ | PROT_WRITE) as i64,
        )
    };
    raw == 0
}

/// Unmaps a mapping made by [`map_rw`] or [`reserve`].
///
/// # Safety
///
/// Nothing touches the range afterwards.
#[inline]
pub(crate) unsafe fn unmap(base: *mut u8, len: usize) {
    let r = unsafe { munmap(base, len) };
    debug_assert!(r.is_ok());
}

/// Sleeps while `word` holds `value`, for at most `chunk_us`
/// microseconds (0 = no limit). It may return early for any reason;
/// the caller re-reads the word.
#[inline]
pub(crate) fn wait_us(word: &AtomicU32, value: u32, chunk_us: u32) {
    unsafe {
        syscall6(
            SYS_ULOCK_WAIT,
            UL_COMPARE_AND_WAIT as i64,
            word.as_ptr() as i64,
            value as i64,
            chunk_us as i64,
            0,
            0,
        )
    };
}

/// Wakes one thread sleeping on the word at `addr`. The kernel looks
/// the address up among its sleepers and never dereferences it, so the
/// word may already be gone.
#[inline]
pub(crate) fn wake(addr: usize) {
    unsafe { syscall3(SYS_ULOCK_WAKE, UL_COMPARE_AND_WAIT as i64, addr as i64, 0) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_commit_write_read_unmap() {
        let len = 4 * 65536;
        let base = reserve(len).unwrap();
        assert!(unsafe { commit(base, 2 * 65536) });
        unsafe {
            base.add(2 * 65536 - 1).write_volatile(0x5A);
            assert_eq!(base.add(2 * 65536 - 1).read_volatile(), 0x5A);
            assert_eq!(base.read_volatile(), 0);
        }
        // committing again, and a larger range, both succeed
        assert!(unsafe { commit(base, 2 * 65536) });
        assert!(unsafe { commit(base, len) });
        unsafe { unmap(base, len) };
    }

    #[test]
    fn wake_on_an_unmapped_address_is_harmless() {
        let base = map_rw(65536).unwrap();
        unsafe { unmap(base, 65536) };
        wake(base as usize);
        wake(base as usize + 64);
    }
}
