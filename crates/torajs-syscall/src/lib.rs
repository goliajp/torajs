//! v0.7 Metal — raw syscall stubs for torajs user binary.
//!
//! **Why this exists**: vision #4 "0 deps" in its complete form
//! requires the AOT-emitted user binary to invoke OS services via
//! direct syscalls — no `libc` / `libSystem` dependency, no
//! `extern { fn malloc/free/write/... }`. This crate provides the
//! Layer-0 substrate every higher Rust sub-crate (mmalloc / io /
//! fmt / str / arr / ...) builds on.
//!
//! ## Scope (v0.7-A1)
//!
//! - aarch64 macOS first (Apple's actual Mach kernel syscall ABI;
//!   intentionally walking past the "Apple doesn't guarantee
//!   syscall stability" disclaimer per takagi's "metal-level
//!   exploration" framing).
//! - aarch64 Linux (`svc #0`, number in `x8`, generic syscall table)
//!   for the static musl target.
//! - x86_64 Linux (`syscall`, number in `rax`, x86_64 table). x86_64
//!   macOS is not covered.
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
//! - Not multi-arch on first ship. aarch64 macOS only at v0.7-A1.
//!   See `STATUS.md` for the per-arch matrix.
//!
//! `#![no_std]` is deferred to v0.7-A1 step 4 once the safe-wrapper
//! layer (including an exit-via-syscall panic_handler) is in place.
//! Step 1 scaffold builds under std to keep the cargo dep tree
//! simple until then.

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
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

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
use arch_aarch64_macos as arch;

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

#[cfg(all(
    any(
        target_arch = "aarch64",
        all(target_arch = "x86_64", target_os = "linux")
    ),
    torajs_census
))]
pub mod census;

// C-ABI exports (`__torajs_syscall_*`) bound at link by the
// 0-Cargo-deps Layer-0 staticlibs (panic-runtime / abort).
#[cfg(any(
    target_arch = "aarch64",
    all(target_arch = "x86_64", target_os = "linux")
))]
pub mod extern_api;

pub mod rlimit;
pub use rlimit::stack_limit;

mod host;
pub use host::{
    DirNames, NoHttpClient, PLATFORM, ReadDir, atomic_wait, atomic_wake_one, capture_backtrace,
    cwd, http_get, main_stack_size, monotonic_hz, monotonic_ticks, outermost_frame,
    process_start_ms, readdir, release_pages_advice, reuse_pages_advice, self_exe_path,
    write_backtrace,
};

pub mod safe;
pub use safe::{
    Errno, close, exit, fstat_size, getentropy, getpid, gettimeofday, madvise, mkdir, mmap_anon_rw,
    munmap, open, open_mode, read, readlink, rmdir, stat_size, unlink, write,
};

#[cfg(target_os = "macos")]
pub use safe::{fcntl_getpath, getdirentries64};

#[cfg(target_os = "linux")]
pub use safe::{getcwd, getdents64};
