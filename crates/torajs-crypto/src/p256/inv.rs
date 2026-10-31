//! Inversion modulo the P-256 field prime and group order by fixed
//! addition chains for `p - 2` and `n - 2` (Fermat's little theorem).
//!
//! Each chain is a public sequence of squarings and multiplications, the
//! same for every input, so the running time does not depend on the value
//! inverted. Names give the exponent built so far: `xK` is `2^K - 1` (K
//! one bits) and `b101` is binary 101. All values are in Montgomery form.
#![forbid(unsafe_code)]

use crate::bn::Mont;

/// `a^(p - 2)`, 255 squarings and 12 multiplications.
///
/// `p - 2` in binary, from the top: 32 ones, 31 zeros, a one, 96 zeros,
/// 94 ones, a zero, a one.
pub(super) fn field_inv(f: &Mont<4>, a: &[u64; 4]) -> [u64; 4] {
    let x2 = f.sq_n_mul(a, 1, a);
    let x3 = f.sq_n_mul(&x2, 1, a);
    let x6 = f.sq_n_mul(&x3, 3, &x3);
    let x12 = f.sq_n_mul(&x6, 6, &x6);
    let x15 = f.sq_n_mul(&x12, 3, &x3);
    let x16 = f.sq_n_mul(&x15, 1, a);
    let x32 = f.sq_n_mul(&x16, 16, &x16);
    // x32 << 15, kept: adding x15 gives x47, and 17 more squarings give
    // x32 << 32
    let i53 = f.sq_n(&x32, 15);
    let x47 = f.mul(&i53, &x15);
    // 32 ones, 31 zeros, a one
    let t = f.sq_n_mul(&i53, 17, a);
    // then 96 zeros and 47 ones, then 47 more ones
    let t = f.sq_n_mul(&t, 143, &x47);
    let t = f.sq_n_mul(&t, 47, &x47);
    // then binary 01
    f.sq_n_mul(&t, 2, a)
}

/// The windows of `n - 2` below its top 128 bits, from the top: shift by
/// the first number of bits, then multiply by `a` raised to the second
/// (an index into the odd powers of [`order_inv`]).
const ORDER_TAIL: [(u32, usize); 26] = [
    (6, 6),
    (5, 3),
    (4, 1),
    (5, 4),
    (5, 5),
    (4, 2),
    (3, 2),
    (3, 2),
    (5, 3),
    (9, 6),
    (6, 4),
    (2, 0),
    (5, 0),
    (6, 4),
    (5, 3),
    (4, 3),
    (5, 3),
    (5, 2),
    (3, 1),
    (10, 6),
    (2, 1),
    (5, 1),
    (5, 1),
    (3, 0),
    (7, 5),
    (6, 4),
];

/// `a^(n - 2)`, 254 squarings and 38 multiplications.
///
/// The top 128 bits of `n - 2` are 32 ones, 32 zeros and 64 ones; the
/// rest is applied by [`ORDER_TAIL`] with the odd powers 1, 11, 101, 111,
/// 1111, 10101 and 101111 (binary).
pub(super) fn order_inv(o: &Mont<4>, a: &[u64; 4]) -> [u64; 4] {
    let b10 = o.sq(a);
    let b11 = o.mul(&b10, a);
    let b101 = o.mul(&b10, &b11);
    let b111 = o.mul(&b10, &b101);
    let b1010 = o.sq(&b101);
    let b1111 = o.mul(&b101, &b1010);
    let b10101 = o.sq_n_mul(&b1010, 1, a);
    let b101010 = o.sq(&b10101);
    let b101111 = o.mul(&b101, &b101010);
    let x6 = o.mul(&b10101, &b101010);
    let x8 = o.sq_n_mul(&x6, 2, &b11);
    let x16 = o.sq_n_mul(&x8, 8, &x8);
    let x32 = o.sq_n_mul(&x16, 16, &x16);
    // 32 ones, 32 zeros, 32 ones, then 32 more ones
    let t = o.sq_n_mul(&x32, 64, &x32);
    let mut t = o.sq_n_mul(&t, 32, &x32);
    let odd = [*a, b11, b101, b111, b1111, b10101, b101111];
    for &(k, i) in &ORDER_TAIL {
        t = o.sq_n_mul(&t, k, &odd[i]);
    }
    t
}
