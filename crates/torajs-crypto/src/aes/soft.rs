//! Bitsliced AES on 64-bit words, four blocks at a time.
//!
//! The state of four blocks is spread over eight `u64` words so that word
//! `i` holds bit `i` of every byte; the S-box is then a fixed Boolean
//! circuit (Boyar–Peralta, 113 gates) applied to all 64 bytes at once.
//! There are no table lookups, so no memory access depends on the key or
//! the data. The layout follows the `ct64` construction of BearSSL.
#![forbid(unsafe_code)]

use super::{MAX_ROUNDS, MAX_WORDS};
use sbox::sbox;

mod sbox;

/// Transposes eight words between the byte-per-lane layout and the
/// bitsliced layout. It is its own inverse.
fn ortho(q: &mut [u64; 8]) {
    #[inline(always)]
    fn swap(q: &mut [u64; 8], i: usize, j: usize, lo: u64, s: u32) {
        let (a, b) = (q[i], q[j]);
        q[i] = (a & lo) | ((b & lo) << s);
        q[j] = ((a & !lo) >> s) | (b & !lo);
    }
    for (i, j) in [(0, 1), (2, 3), (4, 5), (6, 7)] {
        swap(q, i, j, 0x5555_5555_5555_5555, 1);
    }
    for (i, j) in [(0, 2), (1, 3), (4, 6), (5, 7)] {
        swap(q, i, j, 0x3333_3333_3333_3333, 2);
    }
    for (i, j) in [(0, 4), (1, 5), (2, 6), (3, 7)] {
        swap(q, i, j, 0x0f0f_0f0f_0f0f_0f0f, 4);
    }
}

/// Spreads one block (four little-endian words) over two words, leaving
/// gaps for the other three blocks.
fn interleave_in(w: &[u32; 4]) -> (u64, u64) {
    let spread = |x: u32| {
        let mut x = u64::from(x);
        x |= x << 16;
        x &= 0x0000_ffff_0000_ffff;
        x |= x << 8;
        x & 0x00ff_00ff_00ff_00ff
    };
    let [x0, x1, x2, x3] = w.map(spread);
    (x0 | (x2 << 8), x1 | (x3 << 8))
}

fn interleave_out(q0: u64, q1: u64) -> [u32; 4] {
    let gather = |x: u64| {
        let mut x = x & 0x00ff_00ff_00ff_00ff;
        x |= x >> 8;
        x &= 0x0000_ffff_0000_ffff;
        x as u32 | (x >> 16) as u32
    };
    [gather(q0), gather(q1), gather(q0 >> 8), gather(q1 >> 8)]
}

fn shift_rows(q: &mut [u64; 8]) {
    for x in q.iter_mut() {
        let v = *x;
        *x = (v & 0x0000_0000_0000_ffff)
            | ((v & 0x0000_0000_fff0_0000) >> 4)
            | ((v & 0x0000_0000_000f_0000) << 12)
            | ((v & 0x0000_ff00_0000_0000) >> 8)
            | ((v & 0x0000_00ff_0000_0000) << 8)
            | ((v & 0xf000_0000_0000_0000) >> 12)
            | ((v & 0x0fff_0000_0000_0000) << 4);
    }
}

fn mix_columns(q: &mut [u64; 8]) {
    let r: [u64; 8] = core::array::from_fn(|i| q[i].rotate_right(16));
    let rot32 = |x: u64| x.rotate_right(32);
    let [q0, q1, q2, q3, q4, q5, q6, q7] = *q;
    let [r0, r1, r2, r3, r4, r5, r6, r7] = r;
    *q = [
        q7 ^ r7 ^ r0 ^ rot32(q0 ^ r0),
        q0 ^ r0 ^ q7 ^ r7 ^ r1 ^ rot32(q1 ^ r1),
        q1 ^ r1 ^ r2 ^ rot32(q2 ^ r2),
        q2 ^ r2 ^ q7 ^ r7 ^ r3 ^ rot32(q3 ^ r3),
        q3 ^ r3 ^ q7 ^ r7 ^ r4 ^ rot32(q4 ^ r4),
        q4 ^ r4 ^ r5 ^ rot32(q5 ^ r5),
        q5 ^ r5 ^ r6 ^ rot32(q6 ^ r6),
        q6 ^ r6 ^ r7 ^ rot32(q7 ^ r7),
    ];
}

fn inv_shift_rows(q: &mut [u64; 8]) {
    for x in q.iter_mut() {
        let v = *x;
        *x = (v & 0x0000_0000_0000_ffff)
            | ((v & 0x0000_0000_0fff_0000) << 4)
            | ((v & 0x0000_0000_f000_0000) >> 12)
            | ((v & 0x0000_00ff_0000_0000) << 8)
            | ((v & 0x0000_ff00_0000_0000) >> 8)
            | ((v & 0xfff0_0000_0000_0000) >> 4)
            | ((v & 0x000f_0000_0000_0000) << 12);
    }
}

/// Multiplies every byte of the state by `x` in GF(2^8).
fn xtime(q: [u64; 8]) -> [u64; 8] {
    let [q0, q1, q2, q3, q4, q5, q6, q7] = q;
    [q7, q0 ^ q7, q1, q2 ^ q7, q3 ^ q7, q4, q5, q6]
}

/// InvMixColumns as MixColumns after a cheaper step: the inverse matrix
/// is the MixColumns matrix times the circulant `(5, 0, 4, 0)`, which adds
/// `4 * (a[i] ^ a[i + 2])` to bytes `i` and `i + 2` of each column.
fn inv_mix_columns(q: &mut [u64; 8]) {
    let pairs: [u64; 8] = core::array::from_fn(|i| q[i] ^ q[i].rotate_right(32));
    for (x, t) in q.iter_mut().zip(xtime(xtime(pairs))) {
        *x ^= t;
    }
    mix_columns(q);
}

/// The inverse of the S-box's affine map on every byte:
/// `rotl(y, 1) ^ rotl(y, 3) ^ rotl(y, 6) ^ 0x05`.
fn inv_affine(q: &mut [u64; 8]) {
    let p = *q;
    for (i, x) in q.iter_mut().enumerate() {
        *x = p[(i + 7) % 8] ^ p[(i + 5) % 8] ^ p[(i + 2) % 8];
    }
    q[0] = !q[0];
    q[2] = !q[2];
}

/// The inverse S-box on all 64 bytes. The S-box is the affine map after
/// inversion in GF(2^8), so the inversion alone is the S-box after the
/// inverse affine map, and the inverse S-box is that inversion after one
/// more inverse affine map: the same Boolean circuit, no table.
fn inv_sbox(q: &mut [u64; 8]) {
    inv_affine(q);
    sbox(q);
    inv_affine(q);
}

fn add_round_key(q: &mut [u64; 8], sk: &[u64]) {
    for (x, k) in q.iter_mut().zip(sk) {
        *x ^= k;
    }
}

/// Applies the inverse S-box to each byte of a word.
#[cfg(test)]
pub(crate) fn inv_sub_word(x: u32) -> u32 {
    let mut q = [0u64; 8];
    q[0] = u64::from(x);
    ortho(&mut q);
    inv_sbox(&mut q);
    ortho(&mut q);
    q[0] as u32
}

/// Whether InvMixColumns undoes MixColumns, and equals MixColumns applied
/// three times (its matrix has order four), on the state `q`.
#[cfg(test)]
pub(crate) fn inv_mix_columns_agrees(q: [u64; 8]) -> bool {
    let mut inv = q;
    inv_mix_columns(&mut inv);
    let mut cubed = q;
    for _ in 0..3 {
        mix_columns(&mut cubed);
    }
    let mut back = inv;
    mix_columns(&mut back);
    let mut rows = q;
    shift_rows(&mut rows);
    inv_shift_rows(&mut rows);
    inv == cubed && back == q && rows == q
}

/// Applies the S-box to each byte of a word (the key schedule's SubWord).
pub(crate) fn sub_word(x: u32) -> u32 {
    let mut q = [0u64; 8];
    q[0] = u64::from(x);
    ortho(&mut q);
    sbox(&mut q);
    ortho(&mut q);
    q[0] as u32
}

/// FIPS 197 §5.2 key expansion. Returns the round-key words, each the
/// little-endian reading of four key-schedule bytes, and the round count.
/// SubWord goes through the bitsliced S-box, so the schedule does not
/// index a table with key bytes.
///
/// `key.len()` must be 16, 24 or 32; the callers pass fixed-size arrays.
pub(crate) fn expand_key(key: &[u8]) -> ([u32; MAX_WORDS], usize) {
    const RCON: [u32; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];
    let nk = key.len() / 4;
    let rounds = nk + 6;
    debug_assert!(matches!(nk, 4 | 6 | 8));
    let mut w = [0u32; MAX_WORDS];
    for (word, bytes) in w.iter_mut().zip(key.as_chunks::<4>().0) {
        *word = u32::from_le_bytes(*bytes);
    }
    let mut tmp = w[nk - 1];
    for i in nk..4 * (rounds + 1) {
        if i % nk == 0 {
            tmp = sub_word(tmp.rotate_right(8)) ^ RCON[i / nk - 1];
        } else if nk > 6 && i % nk == 4 {
            tmp = sub_word(tmp);
        }
        tmp ^= w[i - nk];
        w[i] = tmp;
    }
    (w, rounds)
}

/// Round keys in bitsliced form: eight words per round.
#[derive(Clone)]
pub(crate) struct Keys {
    sk: [u64; 8 * (MAX_ROUNDS + 1)],
    rounds: usize,
}

impl Keys {
    /// Bitslices the expanded key words (`4 * (rounds + 1)` of them).
    pub(crate) fn new(words: &[u32], rounds: usize) -> Self {
        let mut sk = [0u64; 8 * (MAX_ROUNDS + 1)];
        for (round, w) in words.as_chunks::<4>().0.iter().enumerate() {
            let (a, b) = interleave_in(w);
            let mut q = [a, a, a, a, b, b, b, b];
            ortho(&mut q);
            sk[8 * round..8 * round + 8].copy_from_slice(&q);
        }
        Keys { sk, rounds }
    }

    pub(crate) fn wipe(&mut self) {
        crate::ct::zeroize::zeroize(&mut self.sk);
    }

    /// The bitsliced round-key words in use.
    #[cfg(all(test, target_arch = "aarch64"))]
    pub(crate) fn words(&self) -> &[u64] {
        &self.sk[..8 * (self.rounds + 1)]
    }

    /// Encrypts four blocks in place.
    pub(crate) fn encrypt4(&self, blocks: &mut [[u8; 16]; 4]) {
        let mut q = load4(blocks);
        let sk = &self.sk;
        add_round_key(&mut q, &sk[..8]);
        for round in 1..self.rounds {
            sbox(&mut q);
            shift_rows(&mut q);
            mix_columns(&mut q);
            add_round_key(&mut q, &sk[8 * round..8 * round + 8]);
        }
        sbox(&mut q);
        shift_rows(&mut q);
        add_round_key(&mut q, &sk[8 * self.rounds..8 * self.rounds + 8]);
        store4(q, blocks);
    }

    /// Decrypts four blocks in place: the inverse cipher of FIPS 197 §5.3
    /// on the encryption round keys.
    pub(crate) fn decrypt4(&self, blocks: &mut [[u8; 16]; 4]) {
        let mut q = load4(blocks);
        let sk = &self.sk;
        add_round_key(&mut q, &sk[8 * self.rounds..8 * self.rounds + 8]);
        for round in (1..self.rounds).rev() {
            inv_shift_rows(&mut q);
            inv_sbox(&mut q);
            add_round_key(&mut q, &sk[8 * round..8 * round + 8]);
            inv_mix_columns(&mut q);
        }
        inv_shift_rows(&mut q);
        inv_sbox(&mut q);
        add_round_key(&mut q, &sk[..8]);
        store4(q, blocks);
    }
}

/// Four blocks as a bitsliced state.
#[inline(always)]
fn load4(blocks: &[[u8; 16]; 4]) -> [u64; 8] {
    let mut q = [0u64; 8];
    for (i, b) in blocks.iter().enumerate() {
        let w: [u32; 4] =
            core::array::from_fn(|j| u32::from_le_bytes(b[4 * j..4 * j + 4].try_into().unwrap()));
        (q[i], q[i + 4]) = interleave_in(&w);
    }
    ortho(&mut q);
    q
}

#[inline(always)]
fn store4(mut q: [u64; 8], blocks: &mut [[u8; 16]; 4]) {
    ortho(&mut q);
    for (i, b) in blocks.iter_mut().enumerate() {
        for (j, w) in interleave_out(q[i], q[i + 4]).iter().enumerate() {
            b[4 * j..4 * j + 4].copy_from_slice(&w.to_le_bytes());
        }
    }
}
