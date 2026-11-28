//! AES on the ARMv8 AES instructions: `aese` (AddRoundKey, SubBytes,
//! ShiftRows) and `aesmc` (MixColumns) to encrypt, `aesd` and `aesimc`,
//! their inverses, to decrypt. They run in constant time and read no
//! tables.
//!
//! Every function that executes the instructions carries
//! `#[target_feature(enable = "aes")]`. They are reached only through
//! [`gcm::aarch64`](crate::gcm) and [`Block`], which build their keys only
//! after the caller's [`CpuFeatures`] vouched for the feature.
#![allow(unsafe_code)]

use core::arch::aarch64::*;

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

    /// Round key `k` in a vector register, read from the key schedule
    /// itself rather than from a per-call copy.
    #[inline]
    #[target_feature(enable = "aes")]
    fn ld(k: &[u8; BLOCK_LEN]) -> uint8x16_t {
        // SAFETY: the pointer addresses a whole 16-byte round key.
        unsafe { vld1q_u8(k.as_ptr()) }
    }

    #[inline]
    #[target_feature(enable = "aes")]
    pub(crate) fn encrypt(&self, mut b: uint8x16_t) -> uint8x16_t {
        let last = self.rounds - 1;
        for k in &self.rk[..last] {
            b = vaesmcq_u8(vaeseq_u8(b, Self::ld(k)));
        }
        veorq_u8(
            vaeseq_u8(b, Self::ld(&self.rk[last])),
            Self::ld(&self.rk[self.rounds]),
        )
    }

    /// `N` independent blocks, interleaved so the instruction latencies
    /// overlap.
    #[inline]
    #[target_feature(enable = "aes")]
    pub(crate) fn encrypt_n<const N: usize>(&self, mut b: [uint8x16_t; N]) -> [uint8x16_t; N] {
        let last = self.rounds - 1;
        for k in &self.rk[..last] {
            let k = Self::ld(k);
            for x in &mut b {
                *x = vaesmcq_u8(vaeseq_u8(*x, k));
            }
        }
        let (k, l) = (Self::ld(&self.rk[last]), Self::ld(&self.rk[self.rounds]));
        for x in &mut b {
            *x = veorq_u8(vaeseq_u8(*x, k), l);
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
            st(dk, vaesimcq_u8(Keys::ld(ek)));
        }
        DecKeys { rk, rounds: n }
    }

    fn wipe(&mut self) {
        zeroize(self.rk.as_flattened_mut());
    }

    /// `N` independent blocks, interleaved like [`Keys::encrypt_n`].
    #[inline]
    #[target_feature(enable = "aes")]
    fn decrypt_n<const N: usize>(&self, mut b: [uint8x16_t; N]) -> [uint8x16_t; N] {
        let last = self.rounds - 1;
        for k in &self.rk[..last] {
            let k = Keys::ld(k);
            for x in &mut b {
                *x = vaesimcq_u8(vaesdq_u8(*x, k));
            }
        }
        let (k, l) = (Keys::ld(&self.rk[last]), Keys::ld(&self.rk[self.rounds]));
        for x in &mut b {
            *x = veorq_u8(vaesdq_u8(*x, k), l);
        }
        b
    }
}

#[inline]
#[target_feature(enable = "aes")]
fn st(b: &mut [u8; BLOCK_LEN], v: uint8x16_t) {
    // SAFETY: the pointer addresses a whole 16-byte block.
    unsafe { vst1q_u8(b.as_mut_ptr(), v) }
}

/// Blocks handled per step of the slice loops.
const LANES: usize = 4;

/// Both key schedules, for the block cipher on its own. A [`Block`] is
/// only constructed when the caller's [`CpuFeatures`] has
/// [`Feature::Aarch64Aes`]; that is the invariant every `// SAFETY:`
/// comment below relies on.
#[derive(Clone)]
pub(crate) struct Block {
    enc: Keys,
    dec: DecKeys,
}

impl Block {
    /// Builds the hardware state, or `None` when `cpu` does not vouch for
    /// the AES instructions.
    pub(crate) fn new(words: &[u32], rounds: usize, cpu: CpuFeatures) -> Option<Self> {
        if !cpu.has(Feature::Aarch64Aes) {
            return None;
        }
        let enc = Keys::new(&words[..4 * (rounds + 1)], rounds);
        // SAFETY: `cpu` vouches for FEAT_AES (the contract of
        // `CpuFeatures::with`), which is all `DecKeys::new` executes.
        let dec = unsafe { DecKeys::new(&enc) };
        Some(Block { enc, dec })
    }

    pub(crate) fn wipe(&mut self) {
        self.enc.wipe();
        self.dec.wipe();
    }

    pub(crate) fn encrypt(&self, blocks: &mut [[u8; BLOCK_LEN]]) {
        // SAFETY: a `Block` exists only on a CPU with FEAT_AES.
        unsafe { self.encrypt_hw(blocks) }
    }

    pub(crate) fn decrypt(&self, blocks: &mut [[u8; BLOCK_LEN]]) {
        // SAFETY: a `Block` exists only on a CPU with FEAT_AES.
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
