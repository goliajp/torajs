//! What the block cipher leaves on the stack below its caller: the words
//! an operation wrote there are searched for the round keys in every form
//! an engine holds them, and for the state after the first AddRoundKey,
//! which gives a round key away to whoever knows the block.
#![allow(unsafe_code)]

use std::string::String;
use std::vec::Vec;

use super::{Aes128, Aes192, Aes256, BLOCK_LEN, CRYPT_SCRUB, Core, SETUP_SCRUB, expand_key, soft};
use crate::cpu::CpuFeatures;
use crate::stack_probe::{PAINT, WORDS, after, spill, survey};
use crate::testutil::detected;

fn halves(b: &[u8; BLOCK_LEN]) -> [u64; 2] {
    [
        u64::from_le_bytes(b[..8].try_into().unwrap()),
        u64::from_le_bytes(b[8..].try_into().unwrap()),
    ]
}

/// InvMixColumns of one round key, from the matrix (FIPS 197 §5.3.3).
fn inv_mix(rk: &[u8; BLOCK_LEN]) -> [u8; BLOCK_LEN] {
    let mul = |mut a: u8, mut b: u8| {
        let mut p = 0u8;
        while b != 0 {
            if b & 1 == 1 {
                p ^= a;
            }
            a = (a << 1) ^ if a & 0x80 != 0 { 0x1b } else { 0 };
            b >>= 1;
        }
        p
    };
    core::array::from_fn(|i| {
        let (c, r) = (i / 4 * 4, i % 4);
        [14, 11, 13, 9]
            .iter()
            .enumerate()
            .fold(0, |acc, (j, &m)| acc ^ mul(rk[c + (r + j) % 4], m))
    })
}

/// Everything derived from `key` that an engine may hold in a register:
/// the round keys as bytes, their InvMixColumns images (the decryption
/// keys of the hardware engines), the bitsliced round keys, and the two
/// states `block ^ first round key` for each direction.
fn secrets(key: &[u8], blocks: &[[u8; BLOCK_LEN]]) -> Vec<u64> {
    let (words, rounds) = expand_key(key);
    let words = &words[..4 * (rounds + 1)];
    let rks: Vec<[u8; BLOCK_LEN]> = words
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| core::array::from_fn(|i| w[i / 4].to_le_bytes()[i % 4]))
        .collect();
    let mut s = Vec::new();
    for rk in &rks {
        s.extend(halves(rk));
        s.extend(halves(&inv_mix(rk)));
    }
    s.extend(soft::Keys::new(words, rounds).words());
    for b in blocks {
        for rk in [&rks[0], &rks[rounds]] {
            let x: [u8; BLOCK_LEN] = core::array::from_fn(|i| b[i] ^ rk[i]);
            s.extend(halves(&x));
        }
    }
    s.retain(|&w| w != 0 && w != PAINT && w != u64::MAX);
    s
}

/// Runs key setup and the four methods of every key type on the engine
/// `cpu` selects. Returns what each left behind as `(label, secret words
/// found)`, after checking that the depth the unscrubbed forms reach is
/// within what the scrubbed ones clear.
fn leftovers(cpu: CpuFeatures) -> Vec<(String, usize)> {
    let mut seen = [0u64; WORDS];
    let out = seen.as_mut_ptr();
    let mut left = Vec::new();
    // keys with no repeating structure, so that no round-key word is a
    // value an unrelated computation also produces
    let mut s = 0x6a09_e667_f3bc_c908u64;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 24) as u8
    };
    for key_len in [16, 24, 32] {
        let key: Vec<u8> = (0..key_len).map(|_| next()).collect();
        let core = Core::new_unscrubbed(&key, cpu);
        let engine = if core.is_hardware() {
            "hardware"
        } else {
            "portable"
        };
        // nine blocks: two groups of four and one left over
        let plain: [[u8; BLOCK_LEN]; 9] =
            core::array::from_fn(|_| core::array::from_fn(|_| next()));
        let mut cipher = plain;
        core.crypt_unscrubbed::<false>(&mut cipher);
        let mut all = plain.to_vec();
        all.extend(cipher);
        let secrets = secrets(&key, &all);

        // the probe reports a value left the way a spill leaves it
        let n = secrets.len().min(64);
        after!(out, spill(&secrets[..n]));
        let (found, _) = survey(&seen, &secrets);
        assert!(found >= n, "the probe misses a spill");

        // with no scrub after it, the depth an operation's frames reach is
        // what the scrub has to cover
        after!(out, drop(Core::new_unscrubbed(&key, cpu)));
        let (found, depth) = survey(&seen, &secrets);
        assert!(found > 0, "{engine} key setup leaves nothing to clear");
        assert!(
            (64..=8 * SETUP_SCRUB).contains(&depth),
            "{engine} setup depth {depth}"
        );
        let mut b = plain;
        after!(out, core.crypt_unscrubbed::<false>(&mut b));
        let (_, depth) = survey(&seen, &secrets);
        assert!(depth <= 8 * CRYPT_SCRUB, "{engine} encrypt depth {depth}");
        after!(out, core.crypt_unscrubbed::<true>(&mut b));
        let (_, depth) = survey(&seen, &secrets);
        assert!(depth <= 8 * CRYPT_SCRUB, "{engine} decrypt depth {depth}");
        assert_eq!(b, plain);
        drop(core);

        macro_rules! run {
            ($ty:ident) => {{
                let key = key[..].try_into().unwrap();
                let aes = after!(out, $ty::new(key, cpu));
                let mut note = |what: &str, seen: &[u64; WORDS]| {
                    let (found, depth) = survey(seen, &secrets);
                    let name = stringify!($ty);
                    left.push((
                        std::format!("{name} {engine} {what} ({depth} B deep)"),
                        found,
                    ));
                };
                // returning the key by value copies it through the
                // constructor's frames when moves are not optimized away,
                // and no clearing from inside reaches those
                if !cfg!(debug_assertions) {
                    note("new", &seen);
                }
                let mut b = plain;
                after!(out, aes.encrypt_blocks(&mut b));
                note("encrypt_blocks", &seen);
                assert_eq!(b, cipher);
                after!(out, aes.decrypt_blocks(&mut b));
                note("decrypt_blocks", &seen);
                assert_eq!(b, plain);
                let mut one = plain[0];
                after!(out, aes.encrypt_block(&mut one));
                note("encrypt_block", &seen);
                assert_eq!(one, cipher[0]);
                after!(out, aes.decrypt_block(&mut one));
                note("decrypt_block", &seen);
                assert_eq!(one, plain[0]);
            }};
        }
        match key_len {
            16 => run!(Aes128),
            24 => run!(Aes192),
            _ => run!(Aes256),
        }
    }
    left
}

#[test]
fn nothing_secret_is_left_below_the_caller() {
    let mut report = leftovers(CpuFeatures::portable());
    let hardware = super::tests::hardware();
    if hardware {
        report.extend(leftovers(detected()));
    }
    std::println!(
        "stack probe: {} operations, hardware engine {}",
        report.len(),
        if hardware { "included" } else { "absent" }
    );
    report.retain(|(_, found)| *found > 0);
    assert!(report.is_empty(), "{report:#?}");
}
