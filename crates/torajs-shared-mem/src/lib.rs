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

#![no_std]

#[cfg(test)]
extern crate std;

pub mod atomics_plain;
pub mod byteorder;
pub mod timeout;
pub mod width;

pub use byteorder::ByteOrder;
pub use timeout::Timeout;
pub use width::{RmwOp, Width};
