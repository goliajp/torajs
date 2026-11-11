//! The Windows half of what the host reports, over kernel32. What
//! kernel32 alone does not answer (the release and build, the host
//! name, the per-CPU times, the account entry) is `None` here.

use super::{Cpu, Passwd, Uname};
use crate::win32::{GetActiveProcessorCount, GetTickCount64};

/// `MEMORYSTATUSEX`.
#[repr(C)]
struct MemoryStatus {
    len: u32,
    load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page_file: u64,
    avail_page_file: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended_virtual: u64,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
}

/// `ALL_PROCESSOR_GROUPS`.
const ALL_GROUPS: u16 = 0xffff;

#[inline]
pub(super) fn uname(field: Uname, buf: &mut [u8; 256]) -> Option<usize> {
    let text: &[u8] = match field {
        Uname::Sysname => b"Windows_NT",
        Uname::Machine => b"x86_64",
        Uname::Release | Uname::Version | Uname::Nodename => return None,
    };
    buf[..text.len()].copy_from_slice(text);
    Some(text.len())
}

#[inline]
pub(super) fn available_parallelism() -> Option<u32> {
    let n = unsafe { GetActiveProcessorCount(ALL_GROUPS) };
    (n != 0).then_some(n)
}

#[inline]
pub(super) fn cpus(_visit: impl FnMut(Cpu<'_>)) -> Option<u32> {
    None
}

#[inline]
fn memory_status() -> Option<MemoryStatus> {
    let mut s = MemoryStatus {
        len: core::mem::size_of::<MemoryStatus>() as u32,
        load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page_file: 0,
        avail_page_file: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended_virtual: 0,
    };
    (unsafe { GlobalMemoryStatusEx(&mut s) } != 0).then_some(s)
}

#[inline]
pub(super) fn total_memory() -> Option<u64> {
    memory_status().map(|s| s.total_phys)
}

#[inline]
pub(super) fn free_memory() -> Option<u64> {
    memory_status().map(|s| s.avail_phys)
}

#[inline]
pub(super) fn uptime_secs() -> Option<f64> {
    Some(unsafe { GetTickCount64() } as f64 / 1000.0)
}

/// Windows keeps no load average; Node answers zeros there.
#[inline]
pub(super) fn loadavg() -> Option<[f64; 3]> {
    Some([0.0; 3])
}

/// Windows has no numeric user and group ids; Node answers -1 for both,
/// which is all bits set here.
#[inline]
pub(super) fn effective_ids() -> (u32, u32) {
    (u32::MAX, u32::MAX)
}

#[inline]
pub(super) fn passwd(_uid: u32, _buf: &mut [u8]) -> Option<Passwd<'_>> {
    None
}
