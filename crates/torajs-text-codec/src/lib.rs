//! The runtime side of the global `TextEncoder` / `TextDecoder`
//! classes: [`codec`] is the UTF-8 encoder and decoder over bytes,
//! [`ffi`] the kernels the injected classes call.
//!
//! The archive is its own: only a program that names a kernel links it.

pub mod codec;
pub mod ffi;
