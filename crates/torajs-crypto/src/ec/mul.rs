//! Variable-base scalar multiplication with a 4-bit fixed window.
#![forbid(unsafe_code)]

use super::Curve;
use super::point::Projective;
use crate::ct::Choice;
use crate::ct::zeroize::zeroize;

/// `[k] p` for a secret scalar `k` given as little-endian limbs.
///
/// The table holds `[0] p` to `[15] p` in projective form, the point at
/// infinity first, so a zero window needs no special case. Each of the
/// `16 N` windows, top first, costs four doublings, a read of every table
/// entry through a masked select, and one complete addition: the sequence
/// of operations and memory accesses depends on `N` alone.
#[inline(never)]
pub(crate) fn scalar_mul<C: Curve<N>, const N: usize>(
    p: &Projective<C, N>,
    k: &[u64; N],
) -> Projective<C, N> {
    let mut table = [Projective::IDENTITY; 16];
    table[1] = *p;
    for i in 2..16 {
        table[i] = if i % 2 == 0 {
            table[i / 2].double()
        } else {
            table[i - 1].add(p)
        };
    }
    let mut acc = Projective::IDENTITY;
    for &word in k.iter().rev() {
        for shift in (0..64).step_by(4).rev() {
            acc = acc.double().double().double().double();
            let window = (word >> shift) & 0xf;
            let mut sel = Projective::IDENTITY;
            for (i, entry) in (0u64..).zip(&table) {
                sel = Projective::select(Choice::from_eq(i, window), entry, &sel);
            }
            acc = acc.add(&sel);
            for c in [&mut sel.x, &mut sel.y, &mut sel.z] {
                zeroize(c);
            }
        }
    }
    acc
}

/// `[k] p` in affine form; the projective product, which the caller never
/// sees, is wiped. The point at infinity comes out as `(0, 0)`.
pub(crate) fn scalar_mul_affine<C: Curve<N>, const N: usize>(
    p: &Projective<C, N>,
    k: &[u64; N],
) -> ([u64; N], [u64; N]) {
    let mut q = scalar_mul(p, k);
    let xy = q.to_affine();
    for c in [&mut q.x, &mut q.y, &mut q.z] {
        zeroize(c);
    }
    xy
}
