//! SHA-256 block function on the ARMv8 SHA-256 instructions: each
//! `sha256h` / `sha256h2` pair runs four rounds, `sha256su0` /
//! `sha256su1` extend the message schedule four words at a time.
//!
//! The sixteen four-round groups are written out with the schedule in
//! four named registers and the round constants loaded once per call:
//! a loop indexing the schedule by `i % 4` kept it in memory and spent
//! about three times the instructions per block.
//!
//! Compiled only when the target enables `sha2` at build time, so every
//! machine that runs this code has the instructions.
#![allow(unsafe_code)]

use core::arch::aarch64::{
    uint32x4_t, vaddq_u32, vld1q_u8, vld1q_u32, vreinterpretq_u32_u8, vrev32q_u8, vsha256h2q_u32,
    vsha256hq_u32, vsha256su0q_u32, vsha256su1q_u32, vst1q_u32,
};

use super::sha256::{BLOCK_LEN, K};

pub(super) fn compress(h: &mut [u32; 8], blocks: &[[u8; BLOCK_LEN]]) {
    // SAFETY: this module is compiled only with `target_feature = "sha2"`
    // (which implies neon), so the intrinsics are available; every load
    // reads inside `h` (8 words), `K` (64 words) or a 64-byte block, and
    // the stores write inside `h`.
    unsafe {
        let k: [uint32x4_t; 16] = core::array::from_fn(|i| vld1q_u32(K.as_ptr().add(4 * i)));
        let mut abcd = vld1q_u32(h.as_ptr());
        let mut efgh = vld1q_u32(h.as_ptr().add(4));
        for block in blocks {
            let (abcd0, efgh0) = (abcd, efgh);
            let p = block.as_ptr();
            let load = |o: usize| vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p.add(o))));
            let (mut w0, mut w1, mut w2, mut w3) = (load(0), load(16), load(32), load(48));
            // four rounds on schedule words `w` with constants `k`
            let mut rounds = |w: uint32x4_t, k: uint32x4_t| {
                let t = vaddq_u32(w, k);
                let prev = abcd;
                abcd = vsha256hq_u32(abcd, efgh, t);
                efgh = vsha256h2q_u32(efgh, prev, t);
            };
            // the next four schedule words, from the sixteen before them
            let next = |a, b, c, d| vsha256su1q_u32(vsha256su0q_u32(a, b), c, d);
            for g in 0..3 {
                rounds(w0, k[4 * g]);
                w0 = next(w0, w1, w2, w3);
                rounds(w1, k[4 * g + 1]);
                w1 = next(w1, w2, w3, w0);
                rounds(w2, k[4 * g + 2]);
                w2 = next(w2, w3, w0, w1);
                rounds(w3, k[4 * g + 3]);
                w3 = next(w3, w0, w1, w2);
            }
            rounds(w0, k[12]);
            rounds(w1, k[13]);
            rounds(w2, k[14]);
            rounds(w3, k[15]);
            abcd = vaddq_u32(abcd, abcd0);
            efgh = vaddq_u32(efgh, efgh0);
        }
        vst1q_u32(h.as_mut_ptr(), abcd);
        vst1q_u32(h.as_mut_ptr().add(4), efgh);
    }
}
