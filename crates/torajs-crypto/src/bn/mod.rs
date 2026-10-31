//! Big-number arithmetic: limb primitives, Montgomery multiplication over
//! a compile-time number of 64-bit limbs for the prime-order fields and
//! groups of the NIST curves, and over a run-time number of limbs for RSA.
#![forbid(unsafe_code)]

mod limb;
mod mont;
pub(crate) mod nat;

pub(crate) use mont::Mont;

#[cfg(test)]
mod reference;
#[cfg(test)]
mod tests;
