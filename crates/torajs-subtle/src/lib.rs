//! The runtime side of the global `crypto.subtle` object (W3C Web
//! Cryptography API §14): the kernels the injected `SubtleCrypto`
//! class calls, over the primitives of torajs-crypto.
//!
//! The archive is its own: only a program that names a kernel links it.

pub mod digest;
