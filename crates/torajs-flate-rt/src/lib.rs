//! The runtime side of the global `CompressionStream` and
//! `DecompressionStream` classes (WHATWG Compression Standard): the
//! kernels the injected classes call, over the encoder and decoder of
//! torajs-flate.
//!
//! A stream keeps its encoder or decoder state in a private
//! `Uint8Array` of exactly the state's size, which the kernels borrow
//! on every call; the array's reference count frees it with the stream.
//!
//! The archive is its own: only a program that names a kernel links it.

pub mod ffi;
pub mod stream;

/// # Safety
/// A link-time stand-in: a program's runtime image provides the real
/// entry point, which records a pending TypeError; unit tests that reach
/// a kernel's error path only need the symbol to resolve.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_type_error(_msg: *const core::ffi::c_char) {}
