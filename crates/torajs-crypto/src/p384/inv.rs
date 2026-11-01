//! Inversion modulo the P-384 field prime and group order by fixed
//! addition chains for `p - 2` and `n - 2` (Fermat's little theorem).
//!
//! Each chain is a public sequence of squarings and multiplications, the
//! same for every input, so the running time does not depend on the value
//! inverted. Names give the exponent built so far: `xK` is `2^K - 1` (K
//! one bits) and `b101` is binary 101. All values are in Montgomery form.
#![forbid(unsafe_code)]

use crate::bn::Mont;

/// `a^(p - 2)`, 383 squarings and 15 multiplications.
///
/// `p - 2` in binary, from the top: 255 ones, a zero, 32 ones, 64 zeros,
/// 30 ones, a zero, a one.
pub(super) fn field_inv(f: &Mont<6>, a: &[u64; 6]) -> [u64; 6] {
    let x2 = f.sq_n_mul(a, 1, a);
    let x3 = f.sq_n_mul(&x2, 1, a);
    let x6 = f.sq_n_mul(&x3, 3, &x3);
    let x12 = f.sq_n_mul(&x6, 6, &x6);
    let x24 = f.sq_n_mul(&x12, 12, &x12);
    let x30 = f.sq_n_mul(&x24, 6, &x6);
    let x31 = f.sq_n_mul(&x30, 1, a);
    let x32 = f.sq_n_mul(&x31, 1, a);
    let x63 = f.sq_n_mul(&x32, 31, &x31);
    let x126 = f.sq_n_mul(&x63, 63, &x63);
    let x252 = f.sq_n_mul(&x126, 126, &x126);
    let x255 = f.sq_n_mul(&x252, 3, &x3);
    // then a zero and 32 ones
    let t = f.sq_n_mul(&x255, 33, &x32);
    // then 64 zeros and 30 ones
    let t = f.sq_n_mul(&t, 94, &x30);
    // then binary 01
    f.sq_n_mul(&t, 2, a)
}

/// The 4-bit sliding windows of `n - 2` below its top 194 ones, from the
/// top: shift by the first number of bits, then multiply by `a` raised to
/// `2 i + 1` for the second number `i`.
const ORDER_TAIL: [(u32, usize); 38] = [
    (6, 3),
    (3, 1),
    (7, 6),
    (6, 6),
    (1, 0),
    (10, 7),
    (3, 2),
    (8, 6),
    (2, 1),
    (6, 5),
    (4, 3),
    (5, 7),
    (3, 2),
    (3, 1),
    (10, 6),
    (9, 6),
    (4, 5),
    (6, 4),
    (3, 0),
    (7, 5),
    (7, 2),
    (5, 3),
    (5, 7),
    (5, 5),
    (4, 5),
    (5, 3),
    (3, 1),
    (7, 1),
    (6, 5),
    (4, 2),
    (3, 1),
    (4, 1),
    (4, 1),
    (6, 2),
    (5, 2),
    (6, 5),
    (1, 0),
    (4, 0),
];

/// `a^(n - 2)`, 381 squarings and 52 multiplications.
///
/// The top 194 bits of `n - 2` are ones, built from `x4`; the remaining
/// 190 bits are applied by [`ORDER_TAIL`] with the odd powers `a^1` to
/// `a^15`.
pub(super) fn order_inv(o: &Mont<6>, a: &[u64; 6]) -> [u64; 6] {
    let a2 = o.sq(a);
    let mut odd = [*a; 8];
    for i in 1..8 {
        odd[i] = o.mul(&odd[i - 1], &a2);
    }
    let (x2, x4) = (&odd[1], &odd[7]);
    let x8 = o.sq_n_mul(x4, 4, x4);
    let x16 = o.sq_n_mul(&x8, 8, &x8);
    let x32 = o.sq_n_mul(&x16, 16, &x16);
    let x64 = o.sq_n_mul(&x32, 32, &x32);
    let x128 = o.sq_n_mul(&x64, 64, &x64);
    let x192 = o.sq_n_mul(&x128, 64, &x64);
    let mut t = o.sq_n_mul(&x192, 2, x2);
    for &(k, i) in &ORDER_TAIL {
        t = o.sq_n_mul(&t, k, &odd[i]);
    }
    t
}
