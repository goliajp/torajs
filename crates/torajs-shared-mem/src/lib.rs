//! Shared data blocks and the Atomics kernel behind `SharedArrayBuffer`.
//!
//! The crate knows nothing about values, element kinds or object
//! headers: it deals in addresses, widths and 64-bit bit patterns
//! (narrow widths zero-extended). Converting between numbers and bit
//! patterns, and sign extension, is the caller's job.
//!
//! - [`width`]: access widths, the read-modify-write operations and
//!   their pure arithmetic.
//! - [`byteorder`]: assembling and splitting byte sequences.
//! - [`timeout`]: the `Atomics.wait` timeout and the chunking of a
//!   finite wait into kernel waits.
//! - [`atomics_plain`]: the Atomics operations on a buffer that only
//!   one thread can reach.
//! - [`bytes`]: tear-free access to shared bytes, one instruction per
//!   access (aarch64).
//! - [`atomics_shared`]: the Atomics operations on shared bytes
//!   (aarch64).
//! - [`resolved`]: what resolving a view's bytes yields.
//! - [`block`]: the shared data block (macOS arm64).
//! - [`waitlist`]: `Atomics.wait` and `Atomics.notify` (macOS arm64).

#![no_std]

#[cfg(test)]
extern crate std;

#[cfg(target_arch = "aarch64")]
mod arch_aarch64;
pub mod atomics_plain;
#[cfg(target_arch = "aarch64")]
pub mod atomics_shared;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod block;
pub mod byteorder;
#[cfg(target_arch = "aarch64")]
pub mod bytes;
pub mod resolved;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod sys;
pub mod timeout;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod waitlist;
pub mod width;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use block::{AllocError, BlockRef, GrowError, SharedBlock};
pub use byteorder::ByteOrder;
#[cfg(target_arch = "aarch64")]
pub use bytes::{SharedBytes, copy_shared};
#[cfg(target_arch = "aarch64")]
pub use resolved::SharedSpan;
pub use resolved::{PrivateSpan, Resolved, Unavailable};
pub use timeout::Timeout;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use waitlist::{Expected, WaitResult};
pub use width::{RmwOp, Width};
