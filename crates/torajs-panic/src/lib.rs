//! Fatal-error helper for the torajs AOT TypeScript runtime.
//!
//! Layer-1 substrate (P7.i-panic, 2026-05-24) — replaces the
//! `__torajs_panic` in `runtime_str.c`. Single extern fn:
//!
//! ```text
//! #[unsafe(no_mangle)]
//! pub unsafe extern "C" fn __torajs_panic(msg: *const u8) -> !
//! ```
//!
//! ## Behavior
//!
//! 1. Writes the NUL-terminated message + `\n` to stderr.
//! 2. If the message starts with `"not yet supported:"` (the
//!    conformance / test262 substrate-boundary marker), skips the
//!    backtrace — emitting one would shift the case from the
//!    "incompatible" bucket to the "true crash" bucket.
//! 3. Otherwise captures up to 32 frames and has the host report
//!    them (`torajs_syscall::write_backtrace`): macOS symbolicates
//!    them with `atos` against the binary's `.dSYM`, Linux prints raw
//!    `0xPC (in <self_path>)` lines for `addr2line`.
//! 4. Calls libc `exit(1)`. Never returns.

use core::ffi::{c_char, c_void};

const STDERR_FILENO: i32 = 2;

unsafe extern "C" {
    fn write(fd: i32, buf: *const c_void, n: usize) -> isize;
    fn exit(code: i32) -> !;
    // c_char (not *const u8) — rustc's
    // suspicious_runtime_symbol_definitions lint (nightly 1.99)
    // requires std-runtime symbols to match the libc prototype.
    fn strlen(s: *const c_char) -> usize;
    fn strncmp(a: *const u8, b: *const u8, n: usize) -> i32;
}

// "not yet supported:" prefix — see module docs.
const SUPPRESS_BT_PREFIX: &[u8] = b"not yet supported:";

#[inline]
unsafe fn write_all_stderr(buf: &[u8]) {
    let mut p = buf.as_ptr() as *const c_void;
    let mut n = buf.len();
    while n > 0 {
        let w = unsafe { write(STDERR_FILENO, p, n) };
        if w <= 0 {
            return;
        }
        let w = w as usize;
        p = unsafe { (p as *const u8).add(w) as *const c_void };
        n -= w;
    }
}

fn self_path(buf: &mut [u8]) -> &[u8] {
    match torajs_syscall::self_exe_path(buf) {
        Some(n) => &buf[..n],
        None => {
            buf[0] = b'?';
            buf[1] = 0;
            &buf[..1]
        }
    }
}

/// `__torajs_panic(msg)` — central fatal-error handler. See module
/// docs for the full behavior contract.
///
/// # Safety
/// `msg` must be a NUL-terminated C string (any pointer ssa_lower
/// emits at a panic site).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_panic(msg: *const u8) -> ! {
    // Step 1 — write message + newline to stderr.
    let msg_len = unsafe { strlen(msg.cast()) };
    unsafe {
        write_all_stderr(core::slice::from_raw_parts(msg, msg_len));
        write_all_stderr(b"\n");
    }

    unsafe {
        // Step 2 — capture frames + symbolicate (unless suppressed).
        let suppress = msg_len >= SUPPRESS_BT_PREFIX.len()
            && strncmp(msg, SUPPRESS_BT_PREFIX.as_ptr(), SUPPRESS_BT_PREFIX.len()) == 0;
        let mut frames: [*mut c_void; 32] = [core::ptr::null_mut(); 32];
        let n = if suppress {
            0
        } else {
            torajs_syscall::capture_backtrace(&mut frames)
        };
        if n > 1 {
            let mut path_buf = [0u8; 4096];
            let path = self_path(&mut path_buf);
            write_all_stderr(b"backtrace:\n");
            torajs_syscall::write_backtrace(path, &frames[..n]);
        }
        exit(1)
    }
}
