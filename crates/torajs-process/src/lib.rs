//! `process.*` surface for the torajs AOT TypeScript runtime.
//!
//! Covers:
//!
//! - `process.exit(code)` — the exit syscall (no return)
//! - `process.cwd() → string` — `fcntl(open("."), F_GETPATH, buf)`
//!   via torajs-syscall (XNU has no `getcwd` syscall — the orthodox
//!   libc impl is exactly this open/fcntl/close trio)
//! - `process.env.NAME → string | undefined` — manual scan of the
//!   `envp` pointer the compiled `main` receives as its 3rd
//!   param (avoids the `_NSGetEnviron` / `getenv` libc dep)
//! - `process.argv → string[]` — populated by `__torajs_argv_init`
//!   at the compiled `main` entry
//! - `process.platform → string` — static `"darwin"` / `"linux"` / etc.
//! - `process.env` as an object — every variable as `NAME, VALUE`
//!   pairs, which the object injected around `process` fills itself from
//! - `process.stdout.write(str)` — libc `printf` (shared stdio buffer)
//! - `process.stderr.write(str)` — the `write(2)` syscall, direct to fd 2
//!
//! The fns are thin wrappers (per-fn body ≤ 20 LOC), kept in one
//! file as a thin-interface fn group rather than one file per fn.
//!
//! ## Buffering
//!
//! `stdout.write` goes through torajs-io's line buffer; `stderr.write`
//! flushes it, then writes fd 2 directly, so `2>&1` keeps the caller's
//! order. The exit flushes it last.
#![feature(optimize_attribute)]

mod os_str;

use core::ffi::c_char;
use core::sync::atomic::{AtomicI32, AtomicPtr, Ordering};
use os_str::{alloc_str, alloc_str_from_cstr};

const STR_HDR_SIZE: usize = torajs_abi::str::STR_HDR_SIZE;
const STR_LEN_OFF: usize = torajs_abi::str::STR_LEN_OFF;
const STDERR_FILENO: i32 = 2;
const PATH_MAX_LEN: usize = 4096;

unsafe extern "C" {
    // v0.7-A3 Step 14-b — 0-libc buffered stdout writer. Replaces
    // libc `printf` + `fflush(NULL)` on the process.stdout.write
    // path. __torajs_io_flush drains torajs-io's process-global
    // line buffer before write(2)-direct stderr so combined
    // `2>&1` redirection still preserves caller-order interleaving.
    fn __torajs_io_write_stdout(buf: *const u8, len: u64);
    fn __torajs_io_flush();
}

#[cfg(not(test))]
unsafe extern "C" {
    fn __torajs_str_alloc_pooled(len: u64) -> *mut u8;
    fn __torajs_str_alloc_pooled_enc(len: u64, is_latin1: i64) -> *mut u8;
    fn __torajs_arr_alloc(initial_cap: u64) -> *mut u8;
    fn __torajs_arr_push(arr: *mut u8, val: i64) -> *mut u8;
    fn __torajs_panic(msg: *const u8) -> !;
    // RFC 20260707 chunk 2 fix-up — the immortal `undefined`
    // sentinel Str cell (torajs-str undef_sentinel.rs); a missing
    // env var IS JS undefined, not null.
    fn __torajs_str_undef() -> *mut u8;
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_alloc_pooled(_len: u64) -> *mut u8 {
    panic!("torajs-process test stub: __torajs_str_alloc_pooled");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_alloc_pooled_enc(_len: u64, _is_latin1: i64) -> *mut u8 {
    panic!("torajs-process test stub: __torajs_str_alloc_pooled_enc");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_arr_alloc(_cap: u64) -> *mut u8 {
    panic!("torajs-process test stub: __torajs_arr_alloc");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_arr_push(_arr: *mut u8, _val: i64) -> *mut u8 {
    panic!("torajs-process test stub: __torajs_arr_push");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_panic(_msg: *const u8) -> ! {
    panic!("torajs-process test stub: __torajs_panic");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_undef() -> *mut u8 {
    panic!("torajs-process test stub: __torajs_str_undef");
}

#[inline]
unsafe fn str_len(s: *const u8) -> u64 {
    unsafe { (s.add(STR_LEN_OFF) as *const u32).read() as u64 }
}

#[inline]
unsafe fn str_data(s: *const u8) -> *const u8 {
    unsafe { s.add(STR_HDR_SIZE) }
}

#[cfg(torajs_census)]
unsafe extern "C" {
    fn __torajs_syscall_census_dump();
    fn __torajs_mmalloc_census_dump();
    fn __torajs_cycle_census_dump();
    fn __torajs_census_emit(name: *const u8, len: usize, value: u64);
}

/// Where the process's own clock stood at `main` (recorded in
/// `__torajs_argv_init`, the first runtime call) and at exit. Same
/// counter as the kernel's `ri_proc_start_abstime`, so the harness can
/// split exec → main → exit without a second clock.
#[cfg(torajs_census)]
mod census {
    use core::sync::atomic::{AtomicU64, Ordering};

    pub static ENTRY_TICKS: AtomicU64 = AtomicU64::new(0);

    #[cfg(target_arch = "aarch64")]
    pub fn now() -> u64 {
        let t: u64;
        unsafe { core::arch::asm!("mrs {}, cntvct_el0", out(reg) t, options(nomem, nostack)) };
        t
    }

    /// The TSC. User space cannot read its rate, so no `tick_hz` line
    /// goes with it.
    #[cfg(target_arch = "x86_64")]
    pub fn now() -> u64 {
        let (lo, hi): (u32, u32);
        unsafe { core::arch::asm!("rdtsc", out("eax") lo, out("edx") hi, options(nomem, nostack)) };
        (u64::from(hi) << 32) | u64::from(lo)
    }

    fn emit(name: &[u8], v: u64) {
        unsafe { super::__torajs_census_emit(name.as_ptr(), name.len(), v) };
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn __torajs_process_census_dump() {
        #[cfg(target_arch = "aarch64")]
        let f: u64;
        #[cfg(target_arch = "aarch64")]
        unsafe {
            core::arch::asm!("mrs {}, cntfrq_el0", out(reg) f, options(nomem, nostack))
        };
        emit(b"process.entry_ticks", ENTRY_TICKS.load(Ordering::Relaxed));
        emit(b"process.exit_ticks", now());
        #[cfg(target_arch = "aarch64")]
        emit(b"process.tick_hz", f);
    }
}

/// The one way out of a program (`process.exit`, the end of `main`, an
/// uncaught throw): flush stdout then stderr, print the census lines
/// under `--cfg torajs_census`, leave through the exit syscall. The heap
/// is not walked. libc `exit` would only import a symbol: the runtime
/// has no atexit handler and buffers nothing in libc stdio.
///
/// # Safety
/// Takes no pointer arguments; never returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_process_exit(code: i64) -> ! {
    unsafe { __torajs_io_flush() };
    #[cfg(torajs_census)]
    unsafe {
        __torajs_syscall_census_dump();
        __torajs_mmalloc_census_dump();
        __torajs_cycle_census_dump();
        census::__torajs_process_census_dump();
    }
    torajs_syscall::exit(code as i32)
}

/// `process.cwd()` → fresh Str. Empty Str on failure.
///
/// # Safety
/// Takes no pointer arguments; the torajs-str pool must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_process_cwd() -> *mut u8 {
    let mut buf = [0u8; PATH_MAX_LEN];
    match torajs_syscall::cwd(&mut buf) {
        Ok(n) => unsafe { alloc_str(&buf[..n]) },
        Err(_) => unsafe { __torajs_str_alloc_pooled(0) },
    }
}

/// Scan the captured `envp` block for `name` — `(value ptr, value
/// len)` BORROWED from the kernel-supplied block (which outlives the
/// process). `None` when absent or before `__torajs_argv_init` ran.
/// Each `envp[i]` is a NUL-terminated `"NAME=VALUE"`; match is exact
/// `NAME` length + byte compare.
fn env_find(name: &[u8]) -> Option<(*const u8, usize)> {
    if name.is_empty() {
        return None;
    }
    let envp = ENVP.load(Ordering::Acquire) as *const *const u8;
    if envp.is_null() {
        return None;
    }
    let mut i: usize = 0;
    loop {
        let entry: *const u8 = unsafe { *envp.add(i) };
        if entry.is_null() {
            return None;
        }
        // Find '=' within the entry; entry is guaranteed NUL-term.
        let mut eq = 0usize;
        loop {
            let b = unsafe { *entry.add(eq) };
            if b == b'=' || b == 0 {
                break;
            }
            eq += 1;
        }
        if eq == name.len()
            && unsafe { *entry.add(eq) } == b'='
            && unsafe { core::slice::from_raw_parts(entry, name.len()) } == name
        {
            // value starts after the '='
            let val_start = unsafe { entry.add(name.len() + 1) };
            let mut vlen = 0usize;
            while unsafe { *val_start.add(vlen) } != 0 {
                vlen += 1;
            }
            return Some((val_start, vlen));
        }
        i += 1;
    }
}

/// `process.env.NAME` — owned Str or NULL. Scans the `envp` block the
/// kernel passes to `main` (captured in `ENVP` by
/// `__torajs_argv_init`), avoiding the libc `getenv` / `_NSGetEnviron`
/// dyld dep.
///
/// # Safety
/// `name_str` is a live Str.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_process_getenv(name_str: *const u8) -> *mut u8 {
    let nlen = unsafe { str_len(name_str) } as usize;
    if nlen == 0 {
        // Empty name never matches — same undefined answer as a
        // missing variable.
        return unsafe { __torajs_str_undef() };
    }
    let name = unsafe { core::slice::from_raw_parts(str_data(name_str), nlen) };
    match env_find(name) {
        Some((ptr, len)) => {
            let bytes = unsafe { core::slice::from_raw_parts(ptr, len) };
            unsafe { alloc_str(bytes) }
        }
        // Missing env var = JS undefined (the sentinel cell, RFC
        // 20260707 chunk 2), so `missing === undefined` holds.
        None => unsafe { __torajs_str_undef() },
    }
}

/// The `NAME=VALUE` entries of the captured `envp` block, split at the
/// first `=`; an entry without one names nothing and is skipped. Empty
/// before `__torajs_argv_init` ran or when the entry passed no block.
struct EnvEntries {
    next: *const *const u8,
}

impl EnvEntries {
    fn new() -> EnvEntries {
        EnvEntries {
            next: ENVP.load(Ordering::Acquire) as *const *const u8,
        }
    }
}

impl Iterator for EnvEntries {
    type Item = (&'static [u8], &'static [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.next.is_null() {
                return None;
            }
            let entry: *const u8 = unsafe { *self.next };
            if entry.is_null() {
                self.next = core::ptr::null();
                return None;
            }
            self.next = unsafe { self.next.add(1) };
            // the block outlives the process, and each entry is NUL-terminated
            let bytes = unsafe { core::ffi::CStr::from_ptr(entry.cast()) }.to_bytes();
            if let Some(eq) = bytes.iter().position(|b| *b == b'=') {
                return Some((&bytes[..eq], &bytes[eq + 1..]));
            }
        }
    }
}

/// `process.env` as an object: every variable as a fresh `Array<Str>`
/// of `NAME, VALUE` pairs, flat, in the order of the block.
///
/// # Safety
/// Takes no pointer arguments; the torajs-str pool and the array
/// runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_process_env_pairs() -> *mut u8 {
    let mut out = unsafe { __torajs_arr_alloc(0) };
    for (name, value) in EnvEntries::new() {
        out = unsafe { __torajs_arr_push(out, alloc_str(name) as i64) };
        out = unsafe { __torajs_arr_push(out, alloc_str(value) as i64) };
    }
    out
}

/// Runtime-internal raw env lookup (torajs-date's TZ probe): `name`
/// is bare bytes, NOT a tr Str. Returns a BORROWED pointer into the
/// envp block (lives for the process) and writes the value length
/// through `out_len`; NULL when the variable is absent or
/// `__torajs_argv_init` hasn't run.
///
/// # Safety
/// `name` points at `name_len` readable bytes; `out_len` is a valid
/// writable slot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_env_lookup_raw(
    name: *const u8,
    name_len: i64,
    out_len: *mut i64,
) -> *const u8 {
    if name.is_null() || name_len <= 0 {
        return core::ptr::null();
    }
    let name = unsafe { core::slice::from_raw_parts(name, name_len as usize) };
    match env_find(name) {
        Some((ptr, len)) => {
            unsafe { *out_len = len as i64 };
            ptr
        }
        None => core::ptr::null(),
    }
}

/// `process.platform`, the host's name for its OS.
///
/// # Safety
/// Takes no pointer arguments; the torajs-str pool must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_process_platform() -> *mut u8 {
    unsafe { alloc_str(torajs_syscall::PLATFORM.as_bytes()) }
}

/// `argc` and `argv` captured at the compiled `main` entry. Written
/// once, before any reader: `ARGV` is stored first and `ARGC`
/// published after it, so a reader that loads `ARGC` with acquire
/// sees the matching `argv` (and a count of 0 before the entry ran).
static ARGC: AtomicI32 = AtomicI32::new(0);
static ARGV: AtomicPtr<*mut c_char> = AtomicPtr::new(core::ptr::null_mut());

/// The `envp` pointer captured at the compiled `main` entry, used by
/// `__torajs_process_getenv` to walk the environment without pulling
/// `_NSGetEnviron` / libc `getenv` into the user binary.
static ENVP: AtomicPtr<*mut c_char> = AtomicPtr::new(core::ptr::null_mut());

/// `__torajs_argv_init(argc, argv, envp)` — main-entry plumbing.
/// Native exec ABI passes `(argc, argv, envp [, apple])` on the
/// stack; WASI passes `(argc, argv)` only and forwards a null `envp`
/// from the codegen entry. Both are stored as raw addresses (the
/// kernel-supplied stack frame outlives the process, so no copy or
/// lifetime gymnastics are needed).
///
/// # Safety
/// `argv` / `envp` must outlive the process. `envp` may be null
/// (WASI) — `__torajs_process_getenv` handles that case.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_argv_init(
    argc: i32,
    argv: *mut *mut c_char,
    envp: *mut *mut c_char,
) {
    #[cfg(torajs_census)]
    census::ENTRY_TICKS.store(census::now(), Ordering::Relaxed);
    ARGV.store(argv, Ordering::Relaxed);
    ARGC.store(argc, Ordering::Release);
    ENVP.store(envp, Ordering::Release);
}

/// `process.argv` → fresh Array<Str>. The executable path fills both
/// slot 0 and slot 1, so the first user argument is at index 2 as it
/// is under a runtime that takes a script path.
///
/// # Safety
/// If `__torajs_argv_init` ran, the `argv` block it captured must still be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_process_argv() -> *mut u8 {
    let argc = ARGC.load(Ordering::Acquire);
    let argv = ARGV.load(Ordering::Relaxed);
    let mut out = unsafe { __torajs_arr_alloc(argc as u64 + 1) };
    for i in 0..argc {
        let cstr = unsafe { argv.add(i as usize).read() };
        let str_v = unsafe { alloc_str_from_cstr(cstr) };
        out = unsafe { __torajs_arr_push(out, str_v as i64) };
        if i == 0 {
            let script = unsafe { alloc_str_from_cstr(cstr) };
            out = unsafe { __torajs_arr_push(out, script as i64) };
        }
    }
    out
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
    let dlen = unsafe { str_len(s) };
    let d = unsafe { str_data(s) };
    unsafe { __torajs_io_write_stdout(d, dlen) };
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
    let dlen = unsafe { str_len(s) } as usize;
    if dlen == 0 {
        return true;
    }
    let mut rest = unsafe { core::slice::from_raw_parts(str_data(s), dlen) };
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

// declared after every entry above so their source lines, which the
// panic locations in their data spell, read the same with or without
// the `os` kernels
mod os;

// the `child_process` kernels, after `os` for the same reason
mod child;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_entries_split_at_the_first_equals_and_skip_bare_names() {
        let block: [*const u8; 5] = [
            c"HOME=/home/u".as_ptr().cast(),
            c"BARE".as_ptr().cast(),
            c"EMPTY=".as_ptr().cast(),
            c"EQ=a=b".as_ptr().cast(),
            core::ptr::null(),
        ];
        ENVP.store(block.as_ptr() as *mut *mut c_char, Ordering::Release);
        let got: Vec<_> = EnvEntries::new().collect();
        ENVP.store(core::ptr::null_mut(), Ordering::Release);
        assert_eq!(
            got,
            [
                (&b"HOME"[..], &b"/home/u"[..]),
                (&b"EMPTY"[..], &b""[..]),
                (&b"EQ"[..], &b"a=b"[..]),
            ]
        );
        assert_eq!(EnvEntries::new().count(), 0);
    }
}
