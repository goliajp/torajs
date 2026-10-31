//! Single-limb arithmetic with explicit carries, all through `u128` so no
//! carry ever becomes a branch.
#![forbid(unsafe_code)]

/// `a + b + carry`, returning `(sum, carry_out)`; `carry` must be 0 or 1
/// for the carry out to be 0 or 1.
#[inline(always)]
pub(crate) const fn adc(a: u64, b: u64, carry: u64) -> (u64, u64) {
    let t = a as u128 + b as u128 + carry as u128;
    (t as u64, (t >> 64) as u64)
}

/// `a - b - borrow`, returning `(difference, borrow_out)` with
/// `borrow_out` 0 or 1; `borrow` must be 0 or 1.
#[inline(always)]
pub(crate) const fn sbb(a: u64, b: u64, borrow: u64) -> (u64, u64) {
    let t = (a as u128).wrapping_sub(b as u128 + borrow as u128);
    (t as u64, (t >> 127) as u64)
}

/// `a * b + c + carry`, returning `(low, high)`. The sum is at most
/// `(2^64 - 1)^2 + 2 (2^64 - 1) = 2^128 - 1`, so it never overflows.
#[inline(always)]
pub(crate) const fn mac(a: u64, b: u64, c: u64, carry: u64) -> (u64, u64) {
    let t = a as u128 * b as u128 + c as u128 + carry as u128;
    (t as u64, (t >> 64) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carries_and_borrows() {
        assert_eq!(adc(u64::MAX, 1, 0), (0, 1));
        assert_eq!(adc(u64::MAX, u64::MAX, 1), (u64::MAX, 1));
        assert_eq!(adc(2, 3, 1), (6, 0));
        assert_eq!(sbb(0, 1, 0), (u64::MAX, 1));
        assert_eq!(sbb(0, u64::MAX, 1), (0, 1));
        assert_eq!(sbb(5, 3, 1), (1, 0));
        assert_eq!(sbb(5, 5, 0), (0, 0));
        assert_eq!(
            mac(u64::MAX, u64::MAX, u64::MAX, u64::MAX),
            (u64::MAX, u64::MAX)
        );
        assert_eq!(mac(1 << 32, 1 << 32, 0, 0), (0, 1));
    }
}
