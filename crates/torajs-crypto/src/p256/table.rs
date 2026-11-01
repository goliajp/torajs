//! Fixed-base multiplication `[k] G` by a comb over a precomputed table of
//! affine generator multiples, the shape of Go's `p256ScalarBaseMult`
//! with fewer tables.
//!
//! The scalar is recoded into 43 signed 6-bit (Booth) windows with
//! digits in `[-32, 32]`. Window `w = j ROUNDS + r` is looked up in table
//! `j`, which holds `[i 2^(6 ROUNDS j)] G` for `i` in `1..=32`, and the
//! rounds `r` run top first, six doublings apart. With 11 tables of 32
//! points (22 KiB) that is 18 doublings and 43 mixed additions, against
//! 255 doublings and 52 additions for the variable-base multiplication;
//! Go keeps all 43 tables (86 KiB) and needs no doublings at all.
//!
//! Every lookup reads the whole 32-entry table through masked selects,
//! negates the result through a masked select, and always performs the
//! addition; a zero digit, for which no entry is chosen, keeps the
//! accumulator through a masked select. The sequence of operations and
//! memory accesses is the same for every scalar.
#![forbid(unsafe_code)]

use super::params::P256;
use super::table_data::{ROUNDS, TABLE, TABLES};
use crate::ct::Choice;
use crate::ct::zeroize::zeroize;
use crate::ec::Curve;
use crate::ec::mul::{booth, window, wipe};
use crate::ec::point::Projective;

/// Booth windows of a 256-bit scalar: the top one reads bits 251 to 257,
/// whose high bit is zero.
const WINDOWS: usize = 43;

const _: () = assert!(TABLES * ROUNDS >= WINDOWS && (TABLES - 1) * ROUNDS < WINDOWS);

/// `[k] G` for a secret scalar `k < 2^256`, little-endian limbs.
#[inline(never)]
pub(super) fn mul_base(k: &[u64; 4]) -> Projective<P256, 4> {
    let f = &P256::FIELD;
    let mut acc = Projective::IDENTITY;
    for r in (0..ROUNDS).rev() {
        if r != ROUNDS - 1 {
            for _ in 0..6 {
                acc = acc.double();
            }
        }
        for (j, table) in TABLE.iter().enumerate() {
            let w = j * ROUNDS + r;
            if w >= WINDOWS {
                continue;
            }
            let (d, neg) = booth::<6>(window(k, 6 * w, 7));
            let (mut x, mut y) = ([0u64; 4], [0u64; 4]);
            for (i, [ex, ey]) in (1u64..).zip(table) {
                let c = Choice::from_eq(i, d);
                x = f.select(c, ex, &x);
                y = f.select(c, ey, &y);
            }
            let mut minus_y = f.sub(&[0; 4], &y);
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
