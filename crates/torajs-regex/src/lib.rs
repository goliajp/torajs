//! Regex substrate for the torajs AOT TypeScript runtime.
//!
//! Parser, Thompson-NFA compiler, Pike-VM matcher and the
//! replace/split/matchAll extern API.
//!
//! ## no_std
//!
//! The crate is `#![no_std]` + `extern crate alloc`. Its allocations
//! route through the active user binary's `#[global_allocator]`
//! (torajs-mmalloc, 16-d), and panics / alloc-errors land on
//! torajs-panic-runtime's active-mode handlers — so a `tr build`
//! binary exercising `.match()` / `.replace()` carries no libc
//! dependency (`nm -u` clean). Error paths write stderr + exit via
//! torajs-syscall (no libc `eprintln!` / `std::process`). cargo unit
//! tests pull `extern crate std` (libtest harness + std allocator).
//!
//! ## Module split (each ≤ 500 LOC HARD RULE)
//!
//! - [`utf8`] — `utf8_len_for / encode_cp / decode_cp`. Used by parser
//!   (for `\u{HHHH}` escape) and VM (for u-flag `.` advance).
//! - [`ucd`] — curated UCD Letter/Number ranges + binary-search
//!   membership. Powers `\p{L}` / `\p{N}` under the u flag.
//! - [`charclass`] — 256-bit ASCII bitmap + inversion bit + Unicode
//!   property bitfield + add/test primitives. One per `OP_CLASS`
//!   instruction in the future Program.
//! - [`node`] — regex AST node kinds + struct + ctor. Memory ownership
//!   is `Vec<Box<Node>> + Option<Box<Node>>` — Rust's Drop recursively
//!   frees the tree (replaces C's manual `node_free`).

#![no_std]

extern crate alloc;

// cargo unit tests need a panic_handler + global allocator + the
// libtest harness; in `tr build` user binaries those come from
// torajs-panic-runtime (active mode) + torajs-mmalloc at link time.
#[cfg(test)]
extern crate std;

/// Write `bytes` to stderr (fd 2) via a raw syscall on the regex error
/// paths; a short write or `EINTR` is ignored (they exit/abort next).
#[cfg(not(target_os = "windows"))]
pub(crate) fn write_stderr(bytes: &[u8]) {
    unsafe {
        torajs_syscall::syscall3(
            torajs_syscall::sysno::SYS_WRITE,
            2,
            bytes.as_ptr() as i64,
            bytes.len() as i64,
        );
    }
}

/// Write `bytes` to stderr, best-effort, through the runtime's `write`:
/// Windows has no syscall to make.
#[cfg(target_os = "windows")]
pub(crate) fn write_stderr(bytes: &[u8]) {
    let _ = unsafe { torajs_syscall::write(torajs_syscall::sysno::STDERR_FD, bytes) };
}

pub mod charclass;
pub mod compiled;
pub mod compiler;
pub mod cpset;
pub mod dfa;
pub mod flags;
pub mod image;
pub mod node;
pub mod onepass;
pub mod parser;
pub mod program;
pub mod regex;
pub mod resolve;
pub mod search_anchors;
pub mod string_trie;
pub mod ucd;
pub mod ucd_emoji_seq;
pub mod ucd_tables;
pub mod utf8;
pub mod utf8_class_expand;
pub mod vm;

#[cfg(test)]
mod empty_iteration_tests;
#[cfg(test)]
mod repeat_reset_tests;

#[cfg(test)]
mod test_stubs;
