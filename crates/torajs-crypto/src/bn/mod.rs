//! Fixed-width big-number arithmetic for the prime-order fields and groups
//! of the NIST curves: limb primitives and Montgomery multiplication over a
//! compile-time number of 64-bit limbs.
#![forbid(unsafe_code)]

mod limb;
mod mont;

pub(crate) use mont::Mont;

#[cfg(test)]
mod reference;
#[cfg(test)]
mod tests;
