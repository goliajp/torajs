//! What the hardware engine leaves on the stack. Each probe paints the
//! stack below the test's frame, runs one operation, and copies the words
//! below the stack pointer out with a loop written in assembly, so that no
//! call of the probe's own lands on them. The words are then searched for
//! the round keys, the hash powers, the hash state and the tag mask.
#![allow(unsafe_code)]

use core::arch::asm;
use std::vec::Vec;

use super::{Gcm, SCRUB_DEPTH};
use crate::aes::{BLOCK_LEN, expand_key};
use crate::gcm::key::Core;
use crate::gcm::soft;
use crate::testutil::{detected, gcm_hardware_detected};

/// Words read below the stack pointer: 16 KiB.
const WORDS: usize = 2048;
const PAINT: u64 = 0xa5c3_5a3c_96e1_691e;

/// Copies the `WORDS` words below the stack pointer to `$out`, nearest
/// first.
macro_rules! below_sp {
    ($out:expr) => {
        // SAFETY: reads the thread's own stack below the stack pointer, which
        // is mapped (the thread stack extends far below these 16 KiB) and
        // which nothing else uses meanwhile; writes `WORDS` words to `$out`.
        unsafe {
            asm!(
                "mov {p}, sp",
                "2:",
                "ldr {t}, [{p}, #-8]!",
                "str {t}, [{o}], #8",
                "subs {n}, {n}, #1",
                "b.ne 2b",
                p = out(reg) _,
                t = out(reg) _,
                o = inout(reg) $out => _,
                n = inout(reg) WORDS => _,
                options(nostack),
            )
        }
    };
}

/// Overwrites the stack the next call will run on.
#[inline(never)]
fn paint() {
    let mut s = [0u64; WORDS + 64];
    for w in &mut s {
        // SAFETY: `w` is a valid `u64` slot.
        unsafe { core::ptr::write_volatile(w, PAINT) };
    }
}

/// Puts `v` on the stack the way a spill would.
#[inline(never)]
fn spill(v: &[u64]) {
    let mut s = [0u64; 64];
    for (d, &x) in s.iter_mut().zip(v) {
        // SAFETY: `d` is a valid `u64` slot.
        unsafe { core::ptr::write_volatile(d, x) };
    }
}

/// The round keys of `key`, `H^1..H^8` and their folds, as the 64-bit
/// halves a vector register holding them stores.
fn secrets(key: &[u8]) -> Vec<u64> {
    let (words, rounds) = expand_key(key);
    let mut s: Vec<u64> = words[..4 * (rounds + 1)]
        .chunks(2)
        .map(|w| u64::from(w[0]) | u64::from(w[1]) << 32)
        .collect();
    let gcm = Gcm::new(&words, rounds, detected()).unwrap();
    let h = soft::load(&gcm.encrypt_block([0; BLOCK_LEN]));
    let mut p = h;
    for _ in 0..8 {
        s.extend([p[0], p[1], p[0] ^ p[1]]);
        p = soft::mul(p, h);
    }
    assert!(s.iter().all(|&w| w != 0 && w != PAINT));
    s
}

/// The 64-bit words a stored 16-byte value leaves in memory.
fn halves(b: &[u8; BLOCK_LEN]) -> [u64; 2] {
    [
        u64::from_le_bytes(b[..8].try_into().unwrap()),
        u64::from_le_bytes(b[8..].try_into().unwrap()),
    ]
}

/// What one seal or open of `pt` keeps in registers beyond the key: every
/// GHASH state from the first AAD block to the length block, the hashed
/// pre-counter block and its hashing states for an IV that is not 12
/// bytes, the tag mask `E_K(J0)` and the keystream. The second vector
/// holds the bytes of the mask and of the final hash, which the tag
/// computation may keep one per register.
fn op_secrets(key: &[u8], iv: &[u8], aad: &[u8], pt: &[u8]) -> (Vec<u64>, Vec<u8>) {
    let (words, rounds) = expand_key(key);
    let g = soft::Gcm::new(&words, rounds);
    let mut s = Vec::new();
    let mut y = [0u64; 2];
    let absorb = |s: &mut Vec<u64>, y: &mut [u64; 2], data: &[u8]| {
        for block in data.chunks(BLOCK_LEN) {
            g.ghash(y, block);
            s.extend(*y);
        }
    };
    let j0 = if iv.len() == 12 {
        let mut j0 = [0u8; BLOCK_LEN];
        j0[..12].copy_from_slice(iv);
        j0[15] = 1;
        j0
    } else {
        let mut lens = [0u8; BLOCK_LEN];
        lens[8..].copy_from_slice(&(iv.len() as u64 * 8).to_be_bytes());
        absorb(&mut s, &mut y, iv);
        absorb(&mut s, &mut y, &lens);
        let j0 = soft::store(y);
        s.extend(halves(&j0));
        y = [0; 2];
        j0
    };
    let mut ct = pt.to_vec();
    let ctr0 = u32::from_be_bytes(j0[12..].try_into().unwrap());
    for (i, c) in ct.chunks_mut(BLOCK_LEN).enumerate() {
        let mut cb = j0;
        let ctr = ctr0.wrapping_add(1 + i as u32);
        cb[12..].copy_from_slice(&ctr.to_be_bytes());
        let ks = g.encrypt_block(cb);
        s.extend(halves(&ks));
        for (d, k) in c.iter_mut().zip(ks) {
            *d ^= k;
        }
    }
    let mut lens = [0u8; BLOCK_LEN];
    lens[..8].copy_from_slice(&(aad.len() as u64 * 8).to_be_bytes());
    lens[8..].copy_from_slice(&(pt.len() as u64 * 8).to_be_bytes());
    absorb(&mut s, &mut y, aad);
    absorb(&mut s, &mut y, &ct);
    absorb(&mut s, &mut y, &lens);
    let mask = g.encrypt_block(j0);
    s.extend(halves(&mask));
    s.extend(soft::load(&mask));
    assert!(s.iter().all(|&w| w != 0 && w != PAINT));
    let mut bytes: Vec<u8> = mask.iter().chain(&soft::store(y)).copied().collect();
    bytes.retain(|&b| b != 0);
    (s, bytes)
}

/// Words that hold two of `bytes`, one in each 32-bit half, the way two
/// byte-wide registers spill as a pair.
fn byte_pairs(seen: &[u64; WORDS], bytes: &[u8]) -> usize {
    let is = |h: u64| h < 256 && bytes.contains(&(h as u8));
    seen.iter()
        .filter(|&&w| is(w & 0xffff_ffff) && is(w >> 32))
        .count()
}

/// Secret words found, and the depth in bytes the operation wrote to.
fn survey(seen: &[u64; WORDS], secrets: &[u64]) -> (usize, usize) {
    let found = seen.iter().filter(|w| secrets.contains(w)).count();
    let depth = seen
        .iter()
        .rposition(|&w| w != PAINT)
        .map_or(0, |i| 8 * (i + 1));
    (found, depth)
}

/// Runs `$op` on freshly painted stack, then copies the words below the
/// stack pointer to `$out`.
macro_rules! after {
    ($out:ident, $op:expr) => {{
        paint();
        let r = $op;
        below_sp!($out);
        r
    }};
}

#[test]
fn nothing_secret_is_left_below_the_caller() {
    if !gcm_hardware_detected() {
        return;
    }
    let mut seen = [0u64; WORDS];
    let out = seen.as_mut_ptr();
    let mut left = Vec::new();
    for key in [&[0x3cu8; 16][..], &[0x5au8; 24][..], &[0xa5u8; 32][..]] {
        let secrets = secrets(key);
        after!(out, spill(&secrets));
        let (found, _) = survey(&seen, &secrets);
        assert!(found >= secrets.len(), "the probe misses a spill");

        let core = Core::new(key, detected());
        let mut buf = [0x22u8; 200];
        for iv in [&[9u8; 12][..], &[9u8; 13][..]] {
            // with no scrub after it, the depth an operation's frames reach
            // is what the scrub has to cover
            let mut data = buf;
            let tag = after!(out, core.seal_unscrubbed(iv, b"aad", &mut data));
            let (_, depth) = survey(&seen, &secrets);
            assert!((64..=SCRUB_DEPTH).contains(&depth), "seal depth {depth}");
            let r = after!(
                out,
                core.open_unscrubbed(iv, b"aad", &mut data, &tag.unwrap())
            );
            let (_, depth) = survey(&seen, &secrets);
            assert!((64..=SCRUB_DEPTH).contains(&depth), "open depth {depth}");
            r.unwrap();

            let (mut op, bytes) = op_secrets(key, iv, b"aad", &buf);
            let n = op.len().min(64);
            after!(out, spill(&op[..n]));
            let (found, _) = survey(&seen, &op);
            assert!(found >= n, "the probe misses a spill");
            let pair = u64::from(bytes[0]) | u64::from(bytes[1]) << 32;
            after!(out, spill(&[pair]));
            assert!(
                byte_pairs(&seen, &bytes) > 0,
                "the probe misses a byte pair"
            );
            op.extend(&secrets);
            let tag = after!(out, core.seal(iv, b"aad", &mut buf));
            let (found, depth) = survey(&seen, &op);
            let pairs = byte_pairs(&seen, &bytes);
            if found + pairs > 0 {
                left.push(std::format!(
                    "seal with a {}-byte key and a {}-byte iv leaves {found} words \
                     and {pairs} byte pairs ({depth} B deep)",
                    key.len(),
                    iv.len()
                ));
            }
            let tag = tag.unwrap();
            let r = after!(out, core.open(iv, b"aad", &mut buf, &tag));
            let (found, depth) = survey(&seen, &op);
            let pairs = byte_pairs(&seen, &bytes);
            if found + pairs > 0 {
                left.push(std::format!(
                    "open with a {}-byte key and a {}-byte iv leaves {found} words \
                     and {pairs} byte pairs ({depth} B deep)",
                    key.len(),
                    iv.len()
                ));
            }
            r.unwrap();
        }
        assert_eq!(buf, [0x22; 200]);
    }
    assert!(left.is_empty(), "{left:#?}");
}
