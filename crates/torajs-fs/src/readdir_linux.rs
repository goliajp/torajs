//! `fs.readdirSync` on Linux: `getdents64` pages `struct linux_dirent64`
//! records, whose names end at their NUL inside the record (there is no
//! name-length field), and the directory position lives in the
//! descriptor.

use core::ffi::c_void;

use torajs_syscall::sysno::{DIRENT_D_NAME_OFFSET, DIRENT_D_RECLEN_OFFSET, O_RDONLY};
use torajs_syscall::{close, getdents64, open};

use crate::helpers::{cbuf_len, panic_with, path_copy_to_buf, str_alloc_with};
use crate::{__torajs_arr_alloc, __torajs_arr_push, PATH_MAX_LEN};

/// `fs.readdirSync(path) → string[]`, `.` / `..` skipped, in the order
/// the kernel lists them.
///
/// # Safety
/// `path_str` is a live `*const Str`. Returned pointer is a fresh
/// refcount=1 Array<Str> heap block; each element Str has rc=1.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fs_readdir_sync(path_str: *const c_void) -> *mut c_void {
    let mut buf = [0u8; PATH_MAX_LEN];
    unsafe { path_copy_to_buf(path_str as *const u8, buf.as_mut_ptr(), PATH_MAX_LEN) };
    let Ok(fd) = (unsafe { open(buf.as_ptr(), O_RDONLY) }) else {
        let detail = String::from_utf8_lossy(&buf[..cbuf_len(&buf)]);
        unsafe { panic_with("not yet supported: fs.readdirSync open failed: ", &detail) };
    };
    let mut arr = unsafe { __torajs_arr_alloc(0) };
    let mut dirbuf = [0u8; 8192];
    loop {
        let n = match unsafe { getdents64(fd, &mut dirbuf) } {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => {
                let _ = close(fd);
                let detail = String::from_utf8_lossy(&buf[..cbuf_len(&buf)]);
                unsafe { panic_with("not yet supported: fs.readdirSync read failed: ", &detail) };
            }
        };
        let mut pos = 0usize;
        while pos < n {
            let at = pos + DIRENT_D_RECLEN_OFFSET;
            let reclen = u16::from_ne_bytes([dirbuf[at], dirbuf[at + 1]]) as usize;
            // the kernel never emits a record too short for a name; a
            // zero one would loop forever
            if reclen <= DIRENT_D_NAME_OFFSET {
                break;
            }
            let field = &dirbuf[pos + DIRENT_D_NAME_OFFSET..pos + reclen];
            let name = &field[..field.iter().position(|&b| b == 0).unwrap_or(field.len())];
            if name != b"." && name != b".." {
                let s = unsafe { str_alloc_with(name) };
                arr = unsafe { __torajs_arr_push(arr, s as i64) };
            }
            pos += reclen;
        }
    }
    let _ = close(fd);
    arr
}
