//! `process.stdout.write(s)` / `process.stderr.write(s)`. A payload
//! that is Latin-1 and all ASCII is its own UTF-8 and goes out as it
//! is; any other payload (a Latin-1 byte past 0x7F, a UTF-16 one) is
//! transcoded the way `console.log` writes it.

use super::{
    __torajs_io_flush, __torajs_io_write_stdout, __torajs_panic, STDERR_FILENO, str_data, str_len,
};
use torajs_abi::HEADER_FLAGS_OFF;
use torajs_abi::str::{STR_FLAG_IS_ASCII, STR_FLAG_IS_LATIN1};

#[cfg(not(test))]
unsafe extern "C" {
    fn __torajs_str_write_out_utf8(s: *const u8);
    fn __torajs_str_write_err(s: *const u8);
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_write_out_utf8(_s: *const u8) {
    panic!("torajs-process test stub: __torajs_str_write_out_utf8");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_write_err(_s: *const u8) {
    panic!("torajs-process test stub: __torajs_str_write_err");
}

/// `s`'s payload when it is already UTF-8: Latin-1 with every byte
/// below 0x80 (the header's ASCII hint, or a scan when the hint is
/// clear).
///
/// # Safety
/// `s` is a live Str.
#[inline]
unsafe fn ascii_payload<'a>(s: *const u8) -> Option<&'a [u8]> {
    let flags = unsafe { (s.add(HEADER_FLAGS_OFF) as *const u16).read() };
    if flags & STR_FLAG_IS_LATIN1 == 0 {
        return None;
    }
    let bytes = unsafe { core::slice::from_raw_parts(str_data(s), str_len(s) as usize) };
    (flags & STR_FLAG_IS_ASCII != 0 || bytes.is_ascii()).then_some(bytes)
}

/// `process.stdout.write(s)` → bool. Via torajs-io's 0-libc
/// buffered writer (shared process-global line buffer with the
/// print family). Caller sees the write before the next syscall
/// via the explicit flush at the end.
///
/// # Safety
/// `s` is a live Str.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_process_stdout_write(s: *const u8) -> bool {
    match unsafe { ascii_payload(s) } {
        Some(d) => unsafe { __torajs_io_write_stdout(d.as_ptr(), d.len() as u64) },
        None => unsafe { __torajs_str_write_out_utf8(s) },
    }
    unsafe { __torajs_io_flush() };
    true
}

/// `process.stderr.write(s)` → bool. Via the write(2) syscall (direct
/// to fd 2). Flushing torajs-io before the write drains the stdout
/// buffer so combined `2>&1` redirection preserves caller-order
/// interleaving with `console.log`. Panics on short write /
/// EBADF / EPIPE.
///
/// # Safety
/// `s` is a live Str.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_process_stderr_write(s: *const u8) -> bool {
    // Drain buffered stdout writes first — write(2)-direct skips
    // torajs-io's buffer so without this flush a redirected `2>&1`
    // would see stderr lines printed before still-buffered stdout
    // lines.
    unsafe { __torajs_io_flush() };
    let Some(mut rest) = (unsafe { ascii_payload(s) }) else {
        unsafe { __torajs_str_write_err(s) };
        return true;
    };
    while !rest.is_empty() {
        let w = match unsafe { torajs_syscall::safe::write(STDERR_FILENO, rest) } {
            Ok(w) if w > 0 => w,
            _ => unsafe {
                __torajs_panic(
                    c"not yet supported: process.stderr.write short write"
                        .as_ptr()
                        .cast(),
                )
            },
        };
        rest = &rest[w..];
    }
    true
}
