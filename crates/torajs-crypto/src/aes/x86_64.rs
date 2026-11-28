//! AES on the x86-64 AES-NI instructions: `aesenc` (one full round) and
//! `aesenclast` (the last round, without MixColumns) to encrypt, `aesdec`
//! and `aesdeclast` to decrypt, `aesimc` (InvMixColumns) to derive the
//! decryption round keys. They run in constant time and read no tables.
//!
//! Every function that executes the instructions carries
//! `#[target_feature(enable = "aes")]`. They are reached only through
//! [`gcm::x86_64`](crate::gcm) and [`Block`], which build their keys only
//! after the caller's [`CpuFeatures`] vouched for the feature.
#![allow(unsafe_code)]

use core::arch::x86_64::*;

use super::{BLOCK_LEN, MAX_ROUNDS};
use crate::cpu::{CpuFeatures, Feature};
use crate::ct::zeroize::zeroize;

/// Round keys as bytes, in the order the instructions consume them,
/// 16-byte aligned so that no round-key load splits a cache line.
#[derive(Clone)]
#[repr(C, align(16))]
pub(crate) struct Keys {
    rk: [[u8; BLOCK_LEN]; MAX_ROUNDS + 1],
    rounds: usize,
}

impl Keys {
    /// Takes the expanded key words (`4 * (rounds + 1)` of them) from
    /// [`expand_key`](super::expand_key).
    pub(crate) fn new(words: &[u32], rounds: usize) -> Self {
        let mut rk = [[0u8; BLOCK_LEN]; MAX_ROUNDS + 1];
        for (key, w) in rk.iter_mut().zip(words.as_chunks::<4>().0) {
            for (bytes, word) in key.as_chunks_mut::<4>().0.iter_mut().zip(w) {
                *bytes = word.to_le_bytes();
            }
        }
        Keys { rk, rounds }
    }

    pub(crate) fn wipe(&mut self) {
        zeroize(self.rk.as_flattened_mut());
    }

    /// Round key `k` in a vector register.
    #[inline]
    #[target_feature(enable = "aes")]
    fn ld(k: &[u8; BLOCK_LEN]) -> __m128i {
        // SAFETY: the pointer addresses a whole 16-byte round key; `loadu`
        // has no alignment requirement.
        unsafe { _mm_loadu_si128(k.as_ptr().cast()) }
    }

    #[inline]
    #[target_feature(enable = "aes")]
    pub(crate) fn encrypt(&self, b: __m128i) -> __m128i {
        let mut b = _mm_xor_si128(b, Self::ld(&self.rk[0]));
        for k in &self.rk[1..self.rounds] {
            b = _mm_aesenc_si128(b, Self::ld(k));
        }
        _mm_aesenclast_si128(b, Self::ld(&self.rk[self.rounds]))
    }

    /// `N` independent blocks, interleaved so the instruction latencies
    /// overlap.
    #[inline]
    #[target_feature(enable = "aes")]
    pub(crate) fn encrypt_n<const N: usize>(&self, mut b: [__m128i; N]) -> [__m128i; N] {
        let k = Self::ld(&self.rk[0]);
        for x in &mut b {
            *x = _mm_xor_si128(*x, k);
        }
        for k in &self.rk[1..self.rounds] {
            let k = Self::ld(k);
            for x in &mut b {
                *x = _mm_aesenc_si128(*x, k);
            }
        }
        let k = Self::ld(&self.rk[self.rounds]);
        for x in &mut b {
            *x = _mm_aesenclast_si128(*x, k);
        }
        b
    }
}

/// Round keys of the equivalent inverse cipher (FIPS 197 §5.3.5): the
/// encryption round keys in reverse order, the inner ones passed through
/// InvMixColumns.
#[derive(Clone)]
#[repr(C, align(16))]
struct DecKeys {
    rk: [[u8; BLOCK_LEN]; MAX_ROUNDS + 1],
    rounds: usize,
}

impl DecKeys {
    #[target_feature(enable = "aes")]
    fn new(enc: &Keys) -> Self {
        let n = enc.rounds;
        let mut rk = [[0u8; BLOCK_LEN]; MAX_ROUNDS + 1];
        rk[0] = enc.rk[n];
        rk[n] = enc.rk[0];
        for (dk, ek) in rk[1..n].iter_mut().zip(enc.rk[1..n].iter().rev()) {
            st(dk, _mm_aesimc_si128(Keys::ld(ek)));
        }
        DecKeys { rk, rounds: n }
    }

    fn wipe(&mut self) {
        zeroize(self.rk.as_flattened_mut());
    }

    /// `N` independent blocks, interleaved like [`Keys::encrypt_n`].
    #[inline]
    #[target_feature(enable = "aes")]
    fn decrypt_n<const N: usize>(&self, mut b: [__m128i; N]) -> [__m128i; N] {
        let k = Keys::ld(&self.rk[0]);
        for x in &mut b {
            *x = _mm_xor_si128(*x, k);
        }
        for k in &self.rk[1..self.rounds] {
            let k = Keys::ld(k);
            for x in &mut b {
                *x = _mm_aesdec_si128(*x, k);
            }
        }
        let k = Keys::ld(&self.rk[self.rounds]);
        for x in &mut b {
            *x = _mm_aesdeclast_si128(*x, k);
        }
        b
    }
}

#[inline]
#[target_feature(enable = "aes")]
fn st(b: &mut [u8; BLOCK_LEN], v: __m128i) {
    // SAFETY: the pointer addresses a whole 16-byte block; `storeu` has no
    // alignment requirement.
    unsafe { _mm_storeu_si128(b.as_mut_ptr().cast(), v) }
}

/// Blocks handled per step of the slice loops.
const LANES: usize = 4;

/// Both key schedules, for the block cipher on its own. A [`Block`] is
/// only constructed when the caller's [`CpuFeatures`] has
/// [`Feature::X86Aes`]; that is the invariant every `// SAFETY:` comment
/// below relies on.
#[derive(Clone)]
pub(crate) struct Block {
    enc: Keys,
    dec: DecKeys,
}

impl Block {
    /// Builds the hardware state, or `None` when `cpu` does not vouch for
    /// AES-NI.
    pub(crate) fn new(words: &[u32], rounds: usize, cpu: CpuFeatures) -> Option<Self> {
        if !cpu.has(Feature::X86Aes) {
            return None;
        }
        let enc = Keys::new(&words[..4 * (rounds + 1)], rounds);
        // SAFETY: `cpu` vouches for AES-NI (the contract of
        // `CpuFeatures::with`), which is all `DecKeys::new` executes.
        let dec = unsafe { DecKeys::new(&enc) };
        Some(Block { enc, dec })
    }

    pub(crate) fn wipe(&mut self) {
        self.enc.wipe();
        self.dec.wipe();
    }

    pub(crate) fn encrypt(&self, blocks: &mut [[u8; BLOCK_LEN]]) {
        // SAFETY: a `Block` exists only on a CPU with AES-NI.
        unsafe { self.encrypt_hw(blocks) }
    }

    pub(crate) fn decrypt(&self, blocks: &mut [[u8; BLOCK_LEN]]) {
        // SAFETY: a `Block` exists only on a CPU with AES-NI.
        unsafe { self.decrypt_hw(blocks) }
    }

    #[inline(never)]
    #[target_feature(enable = "aes")]
    fn encrypt_hw(&self, blocks: &mut [[u8; BLOCK_LEN]]) {
        let (groups, rest) = blocks.as_chunks_mut::<LANES>();
        for group in groups {
            let out = self.enc.encrypt_n(group.each_ref().map(|b| Keys::ld(b)));
            for (b, v) in group.iter_mut().zip(out) {
                st(b, v);
            }
        }
        for b in rest {
            let v = self.enc.encrypt(Keys::ld(b));
            st(b, v);
        }
    }

    #[inline(never)]
    #[target_feature(enable = "aes")]
    fn decrypt_hw(&self, blocks: &mut [[u8; BLOCK_LEN]]) {
        let (groups, rest) = blocks.as_chunks_mut::<LANES>();
        for group in groups {
            let out = self.dec.decrypt_n(group.each_ref().map(|b| Keys::ld(b)));
            for (b, v) in group.iter_mut().zip(out) {
                st(b, v);
            }
        }
        for b in rest {
            let [v] = self.dec.decrypt_n([Keys::ld(b)]);
            st(b, v);
        }
    }
}
