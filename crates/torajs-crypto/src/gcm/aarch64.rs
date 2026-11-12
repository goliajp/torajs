//! GCM on the ARMv8 AES and PMULL instructions.
//!
//! Field elements use the natural polynomial order of [`soft`](super::soft):
//! `rbit` on each byte of a GHASH block yields it directly, so the 64x64
//! `pmull` products need no shifting, and the reduction folds the top two
//! 64-bit limbs with two more `pmull`s by `x^7 + x^2 + x + 1`. Up to eight
//! blocks are hashed per reduction with the precomputed powers
//! `H^1..H^8`, and counter-mode encryption of the same blocks is
//! interleaved with the hashing.
//!
//! A [`Gcm`] is only constructed when the caller's
//! [`CpuFeatures`] has both [`Feature::Aarch64Aes`] and
//! [`Feature::Aarch64Pmull`]; that is the invariant every `// SAFETY:`
//! comment below relies on.
#![allow(unsafe_code)]

use core::arch::aarch64::*;
use core::mem::MaybeUninit;
use core::ptr;
use core::sync::atomic::{Ordering, compiler_fence};

use crate::aes::BLOCK_LEN;
use crate::aes::aarch64::Keys;
use crate::cpu::{CpuFeatures, Feature};
use crate::ct::zeroize::zeroize;
use ghash::{Acc, Powers, fold, natural};

mod ghash;
#[cfg(test)]
mod tests;

/// Blocks per GHASH reduction on the main path.
const WIDE: usize = 8;

/// Bytes [`Gcm::scrub_stack`] clears below its caller's frame. An
/// unscrubbed seal or open of the key type, with the `*_hw` frames below
/// it, reaches about 830 bytes deep when optimized and about 5.5 KiB when
/// not; the tests check that the cleared depth covers it.
const SCRUB_DEPTH: usize = if cfg!(debug_assertions) { 8192 } else { 1024 };

/// Keyed GCM state: round keys and `H^1..H^8`, which the hardware
/// functions read where they are stored rather than from per-call copies.
/// What the compiler still spills of them [`Gcm::scrub_stack`] clears.
#[derive(Clone)]
pub(super) struct Gcm {
    aes: Keys,
    h: Powers,
}

/// Loads 16 bytes from `p`.
///
/// # Safety
///
/// `p` must be valid for reading 16 bytes.
#[inline]
#[target_feature(enable = "aes")]
unsafe fn ld(p: *const u8) -> uint8x16_t {
    // SAFETY: forwarded from the caller.
    unsafe { vld1q_u8(p) }
}

#[inline]
#[target_feature(enable = "aes")]
fn counter(base: uint32x4_t, ctr: u32) -> uint8x16_t {
    vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ctr.to_be(), base))
}

#[inline]
#[target_feature(enable = "aes")]
fn counter_base(prefix: &[u8; 12]) -> uint32x4_t {
    let mut b = [0u8; BLOCK_LEN];
    b[..12].copy_from_slice(prefix);
    // SAFETY: `b` is 16 bytes.
    vreinterpretq_u32_u8(unsafe { ld(b.as_ptr()) })
}

impl Gcm {
    /// Builds the hardware state, or `None` when `cpu` does not vouch for
    /// both AES and PMULL.
    pub(super) fn new(words: &[u32], rounds: usize, cpu: CpuFeatures) -> Option<Self> {
        if !(cpu.has(Feature::Aarch64Aes) && cpu.has(Feature::Aarch64Pmull)) {
            return None;
        }
        let mut gcm = Gcm {
            aes: Keys::new(&words[..4 * (rounds + 1)], rounds),
            h: Powers {
                h: [[0; 2]; WIDE],
                fold: [[0; 2]; WIDE],
            },
        };
        // SAFETY: `cpu` vouches for FEAT_AES and FEAT_PMULL (the contract
        // of `CpuFeatures::with`), which is all `init_powers` executes.
        unsafe { gcm.init_powers() };
        Self::scrub_stack();
        Some(gcm)
    }

    pub(super) fn wipe(&mut self) {
        self.aes.wipe();
        zeroize(self.h.h.as_flattened_mut());
        zeroize(self.h.fold.as_flattened_mut());
    }

    /// Overwrites the stack the `*_hw` functions below ran on. Called after
    /// they return, from a frame that encloses theirs: their register
    /// spills may hold round keys, hash powers and keystream, and only the
    /// compiler knows where, so the whole depth is cleared. Each `*_hw`
    /// function is `inline(never)` so that none of that state lands in the
    /// caller's frame, which this cannot reach; for the same reason the key
    /// type calls this from a frame above its seal and open.
    #[inline(never)]
    pub(super) fn scrub_stack() {
        let mut stack = MaybeUninit::<[uint8x16_t; SCRUB_DEPTH / BLOCK_LEN]>::uninit();
        let p = stack.as_mut_ptr().cast::<uint8x16_t>();
        for i in 0..SCRUB_DEPTH / BLOCK_LEN {
            // SAFETY: slot `i` lies inside `stack`; volatile, so the stores
            // to a buffer that is never read are kept.
            unsafe { ptr::write_volatile(p.add(i), vdupq_n_u8(0)) };
        }
        compiler_fence(Ordering::SeqCst);
    }

    #[inline(never)]
    #[target_feature(enable = "aes")]
    fn init_powers(&mut self) {
        let h = natural(self.aes.encrypt(vdupq_n_u8(0)));
        let hf = fold(h);
        let mut p = h;
        for (slot, f) in self.h.h.iter_mut().zip(&mut self.h.fold) {
            // SAFETY: each pointer addresses two `u64`s.
            unsafe {
                vst1q_u64(slot.as_mut_ptr(), p);
                vst1q_u64(f.as_mut_ptr(), fold(p));
            }
            p = Acc::new(p, h, hf).reduce();
        }
    }

    pub(super) fn encrypt_block(&self, b: [u8; BLOCK_LEN]) -> [u8; BLOCK_LEN] {
        // SAFETY: a `Gcm` exists only when the CPU has FEAT_AES and
        // FEAT_PMULL (see `new`).
        unsafe { self.encrypt_block_hw(b) }
    }

    pub(super) fn ghash(&self, y: &mut [u64; 2], data: &[u8]) {
        // SAFETY: as in `encrypt_block`.
        unsafe { self.ghash_hw(y, data) }
    }

    pub(super) fn seal(&self, prefix: &[u8; 12], ctr: u32, y: &mut [u64; 2], data: &mut [u8]) {
        // SAFETY: as in `encrypt_block`.
        unsafe { self.crypt_hw::<true>(prefix, ctr, y, data) }
    }

    pub(super) fn open(&self, prefix: &[u8; 12], ctr: u32, y: &mut [u64; 2], data: &mut [u8]) {
        // SAFETY: as in `encrypt_block`.
        unsafe { self.crypt_hw::<false>(prefix, ctr, y, data) }
    }

    #[inline(never)]
    #[target_feature(enable = "aes")]
    fn encrypt_block_hw(&self, b: [u8; BLOCK_LEN]) -> [u8; BLOCK_LEN] {
        let mut out = [0u8; BLOCK_LEN];
        // SAFETY: both pointers address 16-byte arrays.
        unsafe {
            let c = self.aes.encrypt(ld(b.as_ptr()));
            vst1q_u8(out.as_mut_ptr(), c);
        }
        out
    }

    /// Hashes `N` blocks read from `src`.
    ///
    /// # Safety
    ///
    /// `src` must be valid for reading `16 * N` bytes.
    #[inline]
    #[target_feature(enable = "aes")]
    unsafe fn ghash_blocks<const N: usize>(
        p: &Powers,
        acc: uint64x2_t,
        src: *const u8,
    ) -> uint64x2_t {
        let mut x = [vdupq_n_u64(0); N];
        for (i, xi) in x.iter_mut().enumerate() {
            // SAFETY: block `i` lies inside the caller's `16 * N` bytes.
            *xi = natural(unsafe { ld(src.add(BLOCK_LEN * i)) });
        }
        p.hash(acc, &x)
    }

    #[inline(never)]
    #[target_feature(enable = "aes")]
    fn ghash_hw(&self, y: &mut [u64; 2], data: &[u8]) {
        // SAFETY: `y` is two `u64`s.
        let mut acc = unsafe { vld1q_u64(y.as_ptr()) };
        let p = &self.h;
        let (wide, rest) = data.as_chunks::<{ WIDE * BLOCK_LEN }>();
        for c in wide {
            // SAFETY: `c` is `16 * WIDE` bytes.
            acc = unsafe { Self::ghash_blocks::<WIDE>(p, acc, c.as_ptr()) };
        }
        let (quads, rest) = rest.as_chunks::<{ 4 * BLOCK_LEN }>();
        for c in quads {
            // SAFETY: `c` is 64 bytes.
            acc = unsafe { Self::ghash_blocks::<4>(p, acc, c.as_ptr()) };
        }
        for c in rest.chunks(BLOCK_LEN) {
            let mut block = [0u8; BLOCK_LEN];
            block[..c.len()].copy_from_slice(c);
            // SAFETY: `block` is 16 bytes.
            acc = unsafe { Self::ghash_blocks::<1>(p, acc, block.as_ptr()) };
        }
        // SAFETY: `y` is two `u64`s.
        unsafe { vst1q_u64(y.as_mut_ptr(), acc) };
    }

    /// Encrypts (`SEAL`) or decrypts `N` blocks at `buf` in place with
    /// counters `ctr..ctr + N` and hashes the ciphertext.
    ///
    /// # Safety
    ///
    /// `buf` must be valid for reading and writing `16 * N` bytes.
    #[inline]
    #[target_feature(enable = "aes")]
    unsafe fn crypt_blocks<const N: usize, const SEAL: bool>(
        k: &Keys,
        p: &Powers,
        base: uint32x4_t,
        ctr: u32,
        acc: uint64x2_t,
        buf: *mut u8,
    ) -> uint64x2_t {
        let mut ctrs = [vdupq_n_u8(0); N];
        for (i, b) in ctrs.iter_mut().enumerate() {
            *b = counter(base, ctr.wrapping_add(i as u32));
        }
        let ks = k.encrypt_n(ctrs);
        let mut ct = [vdupq_n_u64(0); N];
        for (i, (c, k)) in ct.iter_mut().zip(ks).enumerate() {
            // SAFETY: block `i` lies inside the caller's `16 * N` bytes.
            unsafe {
                let ptr = buf.add(BLOCK_LEN * i);
                let input = ld(ptr);
                let output = veorq_u8(input, k);
                *c = natural(if SEAL { output } else { input });
                vst1q_u8(ptr, output);
            }
        }
        p.hash(acc, &ct)
    }

    /// Counter-mode encryption (`SEAL`) or decryption fused with GHASH
    /// over the ciphertext.
    #[inline(never)]
    #[target_feature(enable = "aes")]
    fn crypt_hw<const SEAL: bool>(
        &self,
        prefix: &[u8; 12],
        mut ctr: u32,
        y: &mut [u64; 2],
        data: &mut [u8],
    ) {
        let base = counter_base(prefix);
        // SAFETY: `y` is two `u64`s.
        let mut acc = unsafe { vld1q_u64(y.as_ptr()) };
        let (k, p) = (&self.aes, &self.h);
        let (wide, rest) = data.as_chunks_mut::<{ WIDE * BLOCK_LEN }>();
        for c in wide {
            // SAFETY: `c` is `16 * WIDE` bytes.
            acc = unsafe { Self::crypt_blocks::<WIDE, SEAL>(k, p, base, ctr, acc, c.as_mut_ptr()) };
            ctr = ctr.wrapping_add(WIDE as u32);
        }
        let (quads, rest) = rest.as_chunks_mut::<{ 4 * BLOCK_LEN }>();
        for c in quads {
            // SAFETY: `c` is 64 bytes.
            acc = unsafe { Self::crypt_blocks::<4, SEAL>(k, p, base, ctr, acc, c.as_mut_ptr()) };
            ctr = ctr.wrapping_add(4);
        }
        for c in rest.chunks_mut(BLOCK_LEN) {
            // a stack copy of plaintext, wiped below
            let mut block = [0u8; BLOCK_LEN];
            block[..c.len()].copy_from_slice(c);
            if SEAL && c.len() < BLOCK_LEN {
                // the hash covers the zero-padded ciphertext, so the
                // keystream past the end must not reach it
                let mut ks = [0u8; BLOCK_LEN];
                // SAFETY: `ks` is 16 bytes.
                unsafe { vst1q_u8(ks.as_mut_ptr(), k.encrypt(counter(base, ctr))) };
                for (b, k) in block[..c.len()].iter_mut().zip(ks) {
                    *b ^= k;
                }
                zeroize(&mut ks);
                // SAFETY: `block` is 16 bytes.
                acc = unsafe { Self::ghash_blocks::<1>(p, acc, block.as_ptr()) };
            } else {
                // SAFETY: `block` is 16 bytes.
                acc = unsafe {
                    Self::crypt_blocks::<1, SEAL>(k, p, base, ctr, acc, block.as_mut_ptr())
                };
            }
            ctr = ctr.wrapping_add(1);
            c.copy_from_slice(&block[..c.len()]);
            zeroize(&mut block);
        }
        // SAFETY: `y` is two `u64`s.
        unsafe { vst1q_u64(y.as_mut_ptr(), acc) };
    }
}
