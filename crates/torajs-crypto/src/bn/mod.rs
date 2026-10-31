//! Fixed-width big-number arithmetic for the prime-order fields and groups
//! of the NIST curves: limb primitives and Montgomery multiplication over a
//! compile-time number of 64-bit limbs.
// the P-256 field and scalar code (next step) is the first user outside
// tests
#![cfg_attr(not(test), allow(dead_code, unused_imports))]
#![forbid(unsafe_code)]

mod limb;
mod mont;

pub(crate) use mont::Mont;

#[cfg(test)]
mod reference;
#[cfg(test)]
mod tests;
