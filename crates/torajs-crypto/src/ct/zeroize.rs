//! Wiping secrets so the stores survive optimization.
//!
//! A plain `fill(0)` on a buffer that is never read again is a dead store
//! the optimizer may delete. Volatile writes cannot be removed, and the
//! fence keeps later code from being reordered above them.
//!
//! ```
//! use torajs_crypto::ct::zeroize::zeroize;
//!
//! let mut key = [0x42u8; 32];
//! zeroize(&mut key);
//! assert_eq!(key, [0; 32]);
//! ```
#![allow(unsafe_code)]

use core::sync::atomic::{Ordering, compiler_fence};

use super::Word;

/// Overwrites every element of `buf` with zero.
///
/// The writes are volatile, so they are kept even when `buf` is dropped
/// right afterwards.
///
/// See the [module documentation](crate::ct::zeroize) for an example.
pub fn zeroize<T: Word>(buf: &mut [T]) {
    for slot in buf.iter_mut() {
        // SAFETY: `slot` is a unique, aligned, initialized reference to a
        // `T`, and `T: Word` is a plain integer with no drop glue, so
        // overwriting it in place is a valid write of a `T`.
        unsafe { core::ptr::write_volatile(slot, T::ZERO) };
    }
    compiler_fence(Ordering::SeqCst);
}

/// Overwrites `WORDS` 64-bit words of stack below the caller's frame.
///
/// Called after a function that worked on secrets has returned, from a
/// frame that encloses it: what the compiler spilled of them can only be
/// found by clearing the whole depth the function reached. That function
/// must not be inlined into the caller, whose own frame this cannot reach.
#[inline(never)]
pub(crate) fn scrub_stack<const WORDS: usize>() {
    let mut stack = core::mem::MaybeUninit::<[u64; WORDS]>::uninit();
    let p = stack.as_mut_ptr().cast::<u64>();
    for i in 0..WORDS {
        // SAFETY: slot `i` lies inside `stack`; volatile, so the stores to
        // a buffer that is never read are kept.
        unsafe { core::ptr::write_volatile(p.add(i), 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::zeroize;

    #[test]
    fn clears_every_width() {
        let mut a = [0xffu8; 33];
        let mut b = [u32::MAX; 9];
        let mut c = [u64::MAX; 5];
        zeroize(&mut a);
        zeroize(&mut b);
        zeroize(&mut c);
        assert!(a.iter().all(|&x| x == 0));
        assert!(b.iter().all(|&x| x == 0));
        assert!(c.iter().all(|&x| x == 0));
    }
}
