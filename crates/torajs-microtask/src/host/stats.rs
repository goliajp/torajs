//! The event loop's part of the census (`--cfg torajs_census`, built by
//! the census build that also counts every system call by number):
//! without the cfg [`waited`] is the identity and nothing else exists,
//! so no product carries any of this.
//!
//! Counted beside the system calls (which already give the waits, and
//! the reads, writes and accepts the sources make): the descriptors
//! each wait found ready, the most one wait found, and how many of the
//! sources' calls on loop descriptors answered `EAGAIN` (they report
//! each through [`__torajs_loop_census_eagain`]). The program's one
//! exit writes them with the other census lines, as `census loop.<name>`.

#[cfg(torajs_census)]
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use torajs_syscall::Errno;

#[cfg(torajs_census)]
static READY: AtomicU64 = AtomicU64::new(0);
#[cfg(torajs_census)]
static MOST_READY: AtomicU64 = AtomicU64::new(0);
#[cfg(torajs_census)]
static EAGAINS: AtomicU64 = AtomicU64::new(0);

/// The answer of one wait that entered the kernel, passed through.
#[cfg(not(torajs_census))]
#[inline(always)]
pub(super) fn waited(got: Result<usize, Errno>) -> Result<usize, Errno> {
    got
}

/// The answer of one wait that entered the kernel, counted and passed
/// through.
#[cfg(torajs_census)]
pub(super) fn waited(got: Result<usize, Errno>) -> Result<usize, Errno> {
    if let Ok(n) = got {
        READY.fetch_add(n as u64, Relaxed);
        MOST_READY.fetch_max(n as u64, Relaxed);
    }
    got
}

/// One call a source made on a loop descriptor answered `EAGAIN`.
#[cfg(torajs_census)]
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_loop_census_eagain() {
    EAGAINS.fetch_add(1, Relaxed);
}

/// The loop's census lines; torajs-process's exit calls it.
#[cfg(all(torajs_census, any(target_arch = "aarch64", target_arch = "x86_64")))]
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_loop_census_dump() {
    use torajs_syscall::census::emit;
    emit(b"loop.ready_events", READY.load(Relaxed));
    emit(b"loop.most_ready", MOST_READY.load(Relaxed));
    emit(b"loop.eagain", EAGAINS.load(Relaxed));
}
