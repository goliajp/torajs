//! Raw syscall stubs for torajs user binary.
//!
//! **Why this exists**: vision #4 "0 deps" in its complete form
//! requires the AOT-emitted user binary to invoke OS services via
//! direct syscalls — no `libc` / `libSystem` dependency, no
//! `extern { fn malloc/free/write/... }`. Every higher runtime crate
//! (mmalloc / io / fmt / str / arr / ...) builds on this one.
//!
//! ## Scope
//!
//! - aarch64 macOS first (Apple's actual Mach kernel syscall ABI;
//!   intentionally walking past the "Apple doesn't guarantee
//!   syscall stability" disclaimer per takagi's "metal-level
//!   exploration" framing).
//! - aarch64 Linux (`svc #0`, number in `x8`, generic syscall table)
//!   for the static musl target.
//! - x86_64 Linux (`syscall`, number in `rax`, x86_64 table).
//! - x86_64 macOS (`syscall`, the BSD number tagged `0x2000000` in
//!   `rax`, the macOS table; an error sets the carry flag, as on arm64).
//! - x86_64 Windows: no syscall is made; the same calls go through
//!   kernel32 (`safe_windows.rs`, `win32.rs`), with each Win32 error
//!   mapped to the C runtime's `errno`.
//!
//! ## Architecture
//!
//! Two layers:
//! 1. **Trampoline** ([`syscall6`] + friends) — pure inline asm
//!    that loads syscall number into the platform's "syscall reg"
//!    (`x16` on aarch64 macOS) and `svc` / `syscall` instruction;
//!    returns the raw OS-level result.
//! 2. **Safe wrappers** ([`write`] / [`read`] / [`exit`] / [`mmap`]
//!    / [`munmap`]) — typed front-ends that hide the raw register
//!    convention and surface `Result<T, Errno>`.
//!
//! ## Non-goals
//!
//! - Not a general-purpose `nix`-style binding library. Only the
//!   syscalls torajs's runtime sub-crates actually use are exposed.
//!
//! Builds under std: the test binary needs std's panic_handler.

// the static Linux target's per-thread key values and errno
#![cfg_attr(
    all(
        any(target_arch = "aarch64", target_arch = "x86_64"),
        target_os = "linux",
        target_env = "musl",
        torajs_panic_runtime_active
    ),
    feature(thread_local)
)]

#[cfg(target_os = "macos")]
pub mod sysno;

// the linux tables compile on every host: the elf link reads them to
// emit `_start` for a target other than the one it runs on
pub mod sysno_linux_aarch64;
pub mod sysno_linux_x86_64;

mod sysno_linux_common;

#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
pub use sysno_linux_aarch64 as sysno;

#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
pub use sysno_linux_x86_64 as sysno;

#[cfg(target_os = "windows")]
pub mod sysno_windows;

#[cfg(target_os = "windows")]
pub use sysno_windows as sysno;

#[cfg(target_os = "windows")]
mod win32;

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
pub mod arch_aarch64_macos;

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
pub use arch_aarch64_macos::{syscall0, syscall1, syscall3, syscall6};

#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
pub mod arch_aarch64_linux;

#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
pub use arch_aarch64_linux::{syscall0, syscall1, syscall3, syscall6};

#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
pub mod arch_x86_64_linux;

#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
pub use arch_x86_64_linux::{syscall0, syscall1, syscall3, syscall6};

#[cfg(all(target_arch = "x86_64", target_os = "macos"))]
pub mod arch_x86_64_macos;

#[cfg(all(target_arch = "x86_64", target_os = "macos"))]
pub use arch_x86_64_macos::{syscall0, syscall1, syscall3, syscall6};

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
use arch_aarch64_macos as arch;

#[cfg(all(target_arch = "x86_64", target_os = "macos"))]
use arch_x86_64_macos as arch;

#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
use arch_aarch64_linux as arch;

#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
use arch_x86_64_linux as arch;

// only the runtime staticlib of the static musl target: on a glibc host,
// or in this crate's own tests, these definitions would displace libc's
// and leave `__torajs_auxv`, which only the elf link's `_start` defines,
// unresolved
#[cfg(all(
    any(target_arch = "aarch64", target_arch = "x86_64"),
    target_os = "linux",
    target_env = "musl",
    torajs_panic_runtime_active
))]
pub mod std_platform_linux;

// the keys behind std's thread-local drops on the same target; built for
// this crate's tests on any Linux host
#[cfg(all(
    any(target_arch = "aarch64", target_arch = "x86_64"),
    target_os = "linux",
    any(test, all(target_env = "musl", torajs_panic_runtime_active))
))]
pub mod pthread_key;

#[cfg(all(
    any(target_arch = "aarch64", target_arch = "x86_64"),
    target_os = "linux",
    any(test, all(target_env = "musl", torajs_panic_runtime_active))
))]
pub mod errno_text;

#[cfg(all(any(target_arch = "aarch64", target_arch = "x86_64"), torajs_census))]
pub mod census;

// C-ABI exports (`__torajs_syscall_*`) bound at link by the
// 0-Cargo-deps staticlibs (panic-runtime / abort).
#[cfg(all(
    any(target_arch = "aarch64", target_arch = "x86_64"),
    not(target_os = "windows")
))]
pub mod extern_api;

#[cfg(all(target_arch = "x86_64", target_os = "windows"))]
#[path = "extern_api_windows.rs"]
pub mod extern_api;

pub mod osinfo;

#[cfg(not(target_os = "windows"))]
pub mod rlimit;
#[cfg(not(target_os = "windows"))]
pub use rlimit::stack_limit;
#[cfg(target_os = "windows")]
pub use safe::stack_limit;

pub mod spawn;

#[cfg(target_os = "macos")]
pub mod kq;

#[cfg(not(target_os = "windows"))]
pub mod net;
#[cfg(target_os = "windows")]
#[path = "net_windows.rs"]
pub mod net;

mod host;
pub use host::{
    DirNames, HttpError, HttpRequest, HttpResponse, PLATFORM, ReadDir, atomic_wait,
    atomic_wake_one, capture_backtrace, cwd, http_send, main_stack_size, monotonic_hz,
    monotonic_ticks, outermost_frame, process_start_ms, readdir, release_pages_advice,
    reuse_pages_advice, self_exe_path, self_exe_realpath, write_backtrace,
};

#[cfg(not(target_os = "windows"))]
pub mod safe;
#[cfg(target_os = "windows")]
#[path = "safe_windows.rs"]
pub mod safe;
pub use safe::{
    Errno, access, close, exit, fstat_size, getentropy, getpid, gettimeofday, kill, madvise, mkdir,
    mmap_anon_rw, munmap, open, open_mode, read, readlink, rmdir, stat_size, unlink, write,
};

#[cfg(target_os = "macos")]
pub use safe::{fcntl_getpath, getdirentries64};

#[cfg(target_os = "linux")]
pub use safe::{getcwd, getdents64};

#[cfg(test)]
pub(crate) mod test_children {
    use std::sync::{Mutex, MutexGuard};

    /// Held by every test that starts a child process, from before the
    /// child exists until the test no longer depends on which processes
    /// hold its descriptors. Another thread's child holds a copy of this
    /// test's pipe ends until it execs, so the reader-closed state a test
    /// waits for can arrive late.
    static CHILDREN: Mutex<()> = Mutex::new(());

    /// A test that panicked while holding the lock leaves it poisoned;
    /// the next test takes it anyway, so one failure does not fail others.
    pub(crate) fn lock() -> MutexGuard<'static, ()> {
        CHILDREN.lock().unwrap_or_else(|e| e.into_inner())
    }
}
