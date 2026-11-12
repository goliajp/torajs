//! AES encryption on the ARMv8 AES instructions: `aese` (AddRoundKey,
//! SubBytes, ShiftRows) and `aesmc` (MixColumns), which run in constant
//! time and read no tables.
//!
//! Every function that executes the instructions carries
//! `#[target_feature(enable = "aes")]`. They are reached only through
//! [`gcm::aarch64`](crate::gcm), which builds its key only after the
//! caller's [`CpuFeatures`](crate::cpu::CpuFeatures) vouched for the
//! feature.
#![allow(unsafe_code)]

use core::arch::aarch64::*;

use super::{BLOCK_LEN, MAX_ROUNDS};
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
