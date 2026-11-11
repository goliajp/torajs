//! C-ABI exports for the libc-free 0-dependency staticlibs, on
//! Windows: the same two names the other targets export, over
//! kernel32 and the fail-fast trap.

/// `write(2)` for the libc-free staticlibs: bytes written, or `-errno`.
/// Best-effort, as on every target.
///
/// # Safety
/// `buf` must point to at least `n` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_syscall_write(fd: i32, buf: *const u8, n: usize) -> isize {
    let bytes = unsafe { core::slice::from_raw_parts(buf, n) };
    match unsafe { crate::safe::write(fd, bytes) } {
        Ok(w) => w as isize,
        Err(e) => -(e.0 as isize),
    }
}

/// `abort(3)` for the libc-free staticlibs: `__fastfail(FAST_FAIL_FATAL_APP_EXIT)`,
/// which is what the C runtime's `abort` and std's abort raise. The
/// process ends at once with `STATUS_STACK_BUFFER_OVERRUN`, no handler
/// running, and a crash report is taken.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_syscall_abort() -> ! {
    /// `FAST_FAIL_FATAL_APP_EXIT`.
    const FAST_FAIL_FATAL_APP_EXIT: u32 = 7;
    unsafe {
        core::arch::asm!(
            "int 0x29",
            in("ecx") FAST_FAIL_FATAL_APP_EXIT,
            options(noreturn, nostack)
        )
    }
}
