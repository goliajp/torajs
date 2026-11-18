//! Length-limited canonical Huffman codes for the encoder.
//!
//! Optimal lengths come from Moffat and Katajainen's in-place algorithm
//! over the symbols sorted by frequency; lengths over the limit are then
//! folded back by moving codes down one level at a time until the Kraft
//! sum is exactly one again, the method of miniz and stb.

#![forbid(unsafe_code)]

/// The largest alphabet: literal/length symbols 0 to 287.
pub(super) const MAX_SYMS: usize = 288;

/// Code lengths for the symbols of `freq` (at most [`MAX_SYMS`]), none
/// longer than `limit` (at most 15), written to `lens`. At least two
/// symbols get a nonzero length, so every code is complete, as inflaters
/// that reject incomplete codes require.
pub(super) fn lengths(freq: &[u32], limit: usize, lens: &mut [u8]) {
    let n_all = freq.len().min(lens.len()).min(MAX_SYMS);
    lens.fill(0);
    let mut syms = [(0u32, 0u16); MAX_SYMS];
    let mut n = 0;
    for (s, &f) in freq.iter().enumerate().take(n_all) {
        if f > 0 {
            syms[n] = (f, s as u16);
            n += 1;
        }
    }
    for (s, &f) in freq.iter().enumerate().take(n_all) {
        if n >= 2 {
            break;
        }
        if f == 0 {
            syms[n] = (1, s as u16);
            n += 1;
        }
    }
    let syms = &mut syms[..n];
    syms.sort_unstable();
    let mut depth = [0u32; MAX_SYMS];
    for (d, &(f, _)) in depth.iter_mut().zip(syms.iter()) {
        *d = f;
    }
    let depth = &mut depth[..n];
    minimum_redundancy(depth);

    let limit = limit.clamp(1, 15);
    let mut count = [0u32; 16];
    for &d in depth.iter() {
        count[(d as usize).min(limit)] += 1;
    }
    let mut kraft: u32 = (1..=limit).map(|l| count[l] << (limit - l)).sum();
    while kraft > 1 << limit {
        count[limit] = count[limit].saturating_sub(1);
        if let Some(l) = (1..limit).rev().find(|&l| count[l] != 0) {
            count[l] -= 1;
            count[l + 1] += 2;
        }
        kraft -= 1;
    }
    // the most frequent symbols (at the end) take the shortest codes
    let mut next = syms.iter().rev();
    for (len, &c) in count.iter().enumerate().take(limit + 1).skip(1) {
        for _ in 0..c {
            if let Some(&(_, s)) = next.next()
                && let Some(slot) = lens.get_mut(usize::from(s))
            {
                *slot = len as u8;
            }
        }
    }
}

/// Moffat and Katajainen, "In-place calculation of minimum-redundancy
/// codes": `a` holds frequencies in ascending order and receives the code
/// length of each position.
fn minimum_redundancy(a: &mut [u32]) {
    let n = a.len();
    if n == 0 {
        return;
    }
    if n == 1 {
        a[0] = 1;
        return;
    }
    a[0] += a[1];
    let (mut root, mut leaf) = (0, 2);
    for next in 1..n - 1 {
        if leaf >= n || a[root] < a[leaf] {
            a[next] = a[root];
            a[root] = next as u32;
            root += 1;
        } else {
            a[next] = a[leaf];
            leaf += 1;
        }
        if leaf >= n || (root < next && a[root] < a[leaf]) {
            a[next] += a[root];
            a[root] = next as u32;
            root += 1;
        } else {
            a[next] += a[leaf];
            leaf += 1;
        }
    }
    a[n - 2] = 0;
    for next in (0..n.saturating_sub(2)).rev() {
        a[next] = a.get(a[next] as usize).map_or(0, |&p| p + 1);
    }
    let (mut avail, mut used, mut depth) = (1usize, 0usize, 0u32);
    let mut root = n as isize - 2;
    let mut next = n as isize - 1;
    while avail > 0 {
        while root >= 0 && a[root as usize] == depth {
            used += 1;
            root -= 1;
        }
        while avail > used && next >= 0 {
            a[next as usize] = depth;
            next -= 1;
            avail -= 1;
        }
        avail = 2 * used;
        depth += 1;
        used = 0;
    }
}

/// Canonical codes (RFC 1951 §3.2.2) for `lens`, bit-reversed for the
/// least-significant-bit-first output.
pub(super) const fn codes<const N: usize>(lens: &[u8; N]) -> [u16; N] {
    let mut count = [0u16; 16];
    let mut i = 0;
    while i < N {
        count[(lens[i] & 15) as usize] += 1;
        i += 1;
    }
    count[0] = 0;
    let mut next = [0u16; 16];
    let mut code = 0u16;
    let mut bits = 1;
    while bits < 16 {
        code = (code + count[bits - 1]) << 1;
        next[bits] = code;
        bits += 1;
    }
    let mut out = [0u16; N];
    let mut i = 0;
    while i < N {
        let l = (lens[i] & 15) as usize;
        if l != 0 {
            out[i] = next[l].reverse_bits() >> (16 - l);
            next[l] += 1;
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kraft(lens: &[u8]) -> u64 {
        lens.iter()
            .filter(|&&l| l > 0)
            .map(|&l| 1u64 << (15 - l))
            .sum()
    }

    #[test]
    fn codes_are_complete_and_limited() {
        let mut x = 7u64;
        for round in 0..2000 {
            let n = 2 + round % 287;
            let mut freq = [0u32; MAX_SYMS];
            for f in freq.iter_mut().take(n) {
                x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                // skewed frequencies, many zeros, some huge
                let r = (x >> 33) as u32;
                *f = match r % 4 {
                    0 => 0,
                    1 => r % 3,
                    2 => 1 << (r % 20),
                    _ => r % 1000,
                };
            }
            // the 7-bit limit is only used for the 19 code length symbols
            for limit in [7, 15] {
                if limit == 7 && n > 19 {
                    continue;
                }
                let mut lens = [0u8; MAX_SYMS];
                lengths(&freq[..n], limit, &mut lens[..n]);
                assert_eq!(kraft(&lens[..n]), 1 << 15, "round {round}");
                assert!(lens.iter().all(|&l| usize::from(l) <= limit));
                assert!(lens.iter().filter(|&&l| l > 0).count() >= 2);
                for (s, &f) in freq.iter().enumerate().take(n) {
                    assert!(f == 0 || lens[s] > 0);
                }
            }
        }
    }

    #[test]
    fn huffman_lengths_are_optimal_when_unconstrained() {
        // frequencies 1, 1, 2, 4, 8: lengths 4, 4, 3, 2, 1
        let mut lens = [0u8; 5];
        lengths(&[1, 1, 2, 4, 8], 15, &mut lens);
        assert_eq!(lens, [4, 4, 3, 2, 1]);
    }

    #[test]
    fn canonical_codes_match_the_rfc_example() {
        // RFC 1951 §3.2.2: lengths (3, 3, 3, 3, 3, 2, 4, 4) give codes
        // 010 011 100 101 110 00 1110 1111, here bit-reversed
        let c = codes(&[3, 3, 3, 3, 3, 2, 4, 4]);
        let want = [0b010, 0b011, 0b100, 0b101, 0b110, 0b00, 0b1110, 0b1111];
        let lens = [3, 3, 3, 3, 3, 2, 4, 4];
        for i in 0..8 {
            assert_eq!(c[i], (want[i] as u16).reverse_bits() >> (16 - lens[i]));
        }
    }
}
