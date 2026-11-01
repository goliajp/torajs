//! Variable-base scalar multiplication with 5-bit signed (Booth) windows,
//! and the Booth recoding it shares with the fixed-base tables.
#![forbid(unsafe_code)]

use super::Curve;
use super::point::Projective;
use crate::ct::Choice;
use crate::ct::zeroize::zeroize;

/// Bits `lo - 1 .. lo - 1 + width` of `k`, the low bit first; bit `-1` and
/// the bits above `k` read as zero. `lo` and `width` are public, at most
/// 63 bits wide; the bits of `k` only move through shifts and masks.
pub(crate) fn window<const N: usize>(k: &[u64; N], lo: usize, width: usize) -> u64 {
    // word i of 2k, which has N + 1 words
    let doubled = |i: usize| {
        let cur = if i < N { k[i] << 1 } else { 0 };
        let below = if i > 0 && i <= N { k[i - 1] >> 63 } else { 0 };
        cur | below
    };
    let (i, shift) = (lo / 64, lo % 64);
    let mut v = doubled(i) >> shift;
    if shift + width > 64 {
        v |= doubled(i + 1) << (64 - shift);
    }
    v & ((1 << width) - 1)
}

/// The signed digit of a `W + 1`-bit window `w` read by [`window`] at
/// `lo = W i`: `(|d|, d < 0)` with `|d| <= 2^(W - 1)`. The digits of all
/// windows satisfy `sum d_i 2^(W i) = k` as long as the top window's high
/// bit is zero. Branch-free (the recoding of Go's `boothW5` / `boothW6`).
pub(crate) fn booth<const W: u32>(w: u64) -> (u64, Choice) {
    // all ones when the high bit of the window is set
    let s = ((w >> W) & 1).wrapping_neg();
    let d = ((1 << (W + 1)) - w - 1) & s | w & !s;
    ((d >> 1) + (d & 1), Choice::from_bit((s & 1) as u8))
}

/// Number of 5-bit windows that cover an `N`-limb scalar with a zero top
/// bit to spare for the last digit's sign.
const fn windows5(n: usize) -> usize {
    (64 * n + 5) / 5
}

/// `[k] p` for a secret scalar `k` given as little-endian limbs.
///
/// The table holds `[1] p` to `[16] p` in projective form. Each 5-bit
/// window, top first, is recoded to a digit `d` in `[-16, 16]`; it costs
/// five doublings, a read of every table entry through a masked select
/// (no entry is chosen for `d = 0`, which leaves the point at infinity), a
/// masked negation and one complete addition. The sequence of operations
/// and memory accesses depends on `N` alone.
#[inline(never)]
pub(crate) fn scalar_mul<C: Curve<N>, const N: usize>(
    p: &Projective<C, N>,
    k: &[u64; N],
) -> Projective<C, N> {
    let mut table = [*p; 16];
    for m in 2..=16 {
        table[m - 1] = if m % 2 == 0 {
            table[m / 2 - 1].double()
        } else {
            table[m - 2].add(p)
        };
    }
    let lookup = |w: usize| {
        let (d, neg) = booth::<5>(window(k, 5 * w, 6));
        let mut sel = Projective::IDENTITY;
        for (i, entry) in (1u64..).zip(&table) {
            sel = Projective::select(Choice::from_eq(i, d), entry, &sel);
        }
        let picked = sel.neg(neg);
        wipe(&mut sel);
        picked
    };
    let top = windows5(N) - 1;
    let mut acc = lookup(top);
    for w in (0..top).rev() {
        acc = acc.double().double().double().double().double();
        let mut sel = lookup(w);
        acc = acc.add(&sel);
        wipe(&mut sel);
    }
    for entry in &mut table {
        wipe(entry);
    }
    acc
}

/// Wipes the coordinates of a point that depended on a secret.
pub(crate) fn wipe<C: Curve<N>, const N: usize>(q: &mut Projective<C, N>) {
    for c in [&mut q.x, &mut q.y, &mut q.z] {
        zeroize(c);
    }
}

/// The affine form of a product the caller never sees, which is wiped.
/// The point at infinity comes out as `(0, 0)`.
pub(crate) fn into_affine<C: Curve<N>, const N: usize>(
    mut q: Projective<C, N>,
) -> ([u64; N], [u64; N]) {
    let xy = q.to_affine();
    wipe(&mut q);
    xy
}
