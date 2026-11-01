//! Fixed-base multiplication `[k] G` by a comb over a precomputed table of
//! affine generator multiples, the shape of Go's `p256ScalarBaseMult`
//! with fewer tables.
//!
//! The scalar is recoded into [`windows`]`(N)` signed 6-bit (Booth)
//! windows with digits in `[-32, 32]`. Window `w = j R + r` is looked up
//! in table `j`, which holds `[i 2^(6 R j)] G` for `i` in `1..=32`, and
//! the `R` rounds `r` run top first, six doublings apart: `6 (R - 1)`
//! doublings and one mixed addition per window, against about `64 N`
//! doublings and one addition per 5-bit window for the variable-base
//! multiplication. Go keeps one table per window and needs no doublings.
//!
//! Every lookup reads the whole 32-entry table through masked selects,
//! negates the result through a masked select, and always performs the
//! addition; a zero digit, for which no entry is chosen, keeps the
//! accumulator through a masked select. The sequence of operations and
//! memory accesses is the same for every scalar.
#![forbid(unsafe_code)]

use super::Curve;
use super::mul::{booth, window, wipe};
use super::point::Projective;
use crate::ct::Choice;
use crate::ct::zeroize::zeroize;

/// `T` tables of 32 affine points, each `[x, y]` in Montgomery form.
pub(crate) type Table<const N: usize, const T: usize> = [[[[u64; N]; 2]; 32]; T];

/// Booth windows of an `N`-limb scalar; the top one reaches past bit
/// `64 N`, so its high bit is zero.
pub(crate) const fn windows(n: usize) -> usize {
    (64 * n + 6) / 6
}

/// `[k] G` for a secret scalar `k < 2^(64 N)`, little-endian limbs, from
/// the `T` tables of a comb with `R` rounds.
#[inline(never)]
pub(crate) fn mul_base<C: Curve<N>, const N: usize, const T: usize, const R: usize>(
    table: &Table<N, T>,
    k: &[u64; N],
) -> Projective<C, N> {
    // every window has a table and no table is empty
    const { assert!(T * R >= windows(N) && (T - 1) * R < windows(N)) };
    let f = &C::FIELD;
    let mut acc = Projective::IDENTITY;
    for r in (0..R).rev() {
        if r != R - 1 {
            for _ in 0..6 {
                acc = acc.double();
            }
        }
        for (j, entries) in table.iter().enumerate() {
            let w = j * R + r;
            if w >= windows(N) {
                continue;
            }
            let (d, neg) = booth::<6>(window(k, 6 * w, 7));
            let (mut x, mut y) = ([0u64; N], [0u64; N]);
            for (i, [ex, ey]) in (1u64..).zip(entries) {
                let c = Choice::from_eq(i, d);
                x = f.select(c, ex, &x);
                y = f.select(c, ey, &y);
            }
            let mut minus_y = f.sub(&[0; N], &y);
            y = f.select(neg, &minus_y, &y);
            let mut sum = acc.add_affine(&x, &y);
            acc = Projective::select(Choice::from_eq(d, 0), &acc, &sum);
            for c in [&mut x, &mut y, &mut minus_y] {
                zeroize(c);
            }
            wipe(&mut sum);
        }
    }
    acc
}
