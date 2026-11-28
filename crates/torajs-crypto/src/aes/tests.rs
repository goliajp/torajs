use std::vec;
use std::vec::Vec;

use super::*;
use crate::cpu::CpuFeatures;
use crate::testutil::{aes_hardware_detected, detected, hex, unhex};

/// The S-box from its definition (FIPS 197 §5.1.1): inversion in GF(2^8)
/// followed by the affine map.
fn sbox_reference(x: u8) -> u8 {
    let gmul = |mut a: u8, mut b: u8| {
        let mut p = 0u8;
        while b != 0 {
            if b & 1 == 1 {
                p ^= a;
            }
            let hi = a & 0x80;
            a <<= 1;
            if hi != 0 {
                a ^= 0x1b;
            }
            b >>= 1;
        }
        p
    };
    // x^254 = x^-1 (0 maps to 0)
    let mut inv = 1u8;
    for _ in 0..254 {
        inv = gmul(inv, x);
    }
    let b = inv;
    b ^ b.rotate_left(1) ^ b.rotate_left(2) ^ b.rotate_left(3) ^ b.rotate_left(4) ^ 0x63
}

#[test]
fn bitsliced_sbox_matches_the_definition() {
    for x in 0..=255u8 {
        let word = u32::from_le_bytes([x, x.wrapping_add(1), x ^ 0x5a, !x]);
        let got = soft::sub_word(word).to_le_bytes();
        let want = [x, x.wrapping_add(1), x ^ 0x5a, !x].map(sbox_reference);
        assert_eq!(got, want, "input {x:#04x}");
    }
}

#[test]
fn bitsliced_inverse_sbox_matches_the_definition() {
    let mut inverse = [0u8; 256];
    for x in 0..=255u8 {
        inverse[usize::from(sbox_reference(x))] = x;
    }
    for x in 0..=255u8 {
        let bytes = [x, x.wrapping_add(1), x ^ 0x5a, !x];
        let got = soft::inv_sub_word(u32::from_le_bytes(bytes)).to_le_bytes();
        assert_eq!(
            got,
            bytes.map(|b| inverse[usize::from(b)]),
            "input {x:#04x}"
        );
    }
}

#[test]
fn inverse_mix_columns_and_shift_rows_undo_the_forward_steps() {
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..200 {
        let q = core::array::from_fn(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        });
        assert!(soft::inv_mix_columns_agrees(q));
    }
}

/// FIPS 197 Appendix A.1: the last word of the AES-128 schedule.
#[test]
fn key_expansion() {
    let key = unhex("2b7e151628aed2a6abf7158809cf4f3c");
    let (w, rounds) = expand_key(&key);
    assert_eq!(rounds, 10);
    // FIPS 197 A.1: w[43] = b6630ca6
    assert_eq!(w[43].to_le_bytes(), [0xb6, 0x63, 0x0c, 0xa6]);
    let key = unhex("603deb1015ca71be2b73aef0857d77811f352c073b6108d72d9810a30914dff4");
    let (w, rounds) = expand_key(&key);
    assert_eq!(rounds, 14);
    // FIPS 197 A.3: w[59] = 706c631e
    assert_eq!(w[59].to_le_bytes(), [0x70, 0x6c, 0x63, 0x1e]);
}

/// FIPS 197 Appendix C.1–C.3.
const FIPS197: [(&str, &str); 3] = [
    (
        "000102030405060708090a0b0c0d0e0f",
        "69c4e0d86a7b0430d8cdb78070b4c55a",
    ),
    (
        "000102030405060708090a0b0c0d0e0f1011121314151617",
        "dda97ca4864cdfe06eaf70a0ec0d7191",
    ),
    (
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        "8ea2b7ca516745bfeafc49904b496089",
    ),
];

const PLAIN: &str = "00112233445566778899aabbccddeeff";

#[test]
fn soft_fips197_vectors() {
    for (key, want) in FIPS197 {
        let (w, rounds) = expand_key(&unhex(key));
        let keys = soft::Keys::new(&w[..4 * (rounds + 1)], rounds);
        let pt: [u8; 16] = unhex(PLAIN).try_into().unwrap();
        // the same block in every lane, and a different one in lane 2, to
        // catch lane mix-ups
        let mut blocks = [pt, pt, [0; 16], pt];
        keys.encrypt4(&mut blocks);
        for i in [0, 1, 3] {
            assert_eq!(hex(&blocks[i]), want, "key {key} lane {i}");
        }
        let mut lone = [[0; 16]; 4];
        keys.encrypt4(&mut lone);
        assert_eq!(blocks[2], lone[0]);
        keys.decrypt4(&mut blocks);
        assert_eq!(blocks, [pt, pt, [0; 16], pt], "key {key} decrypts");
    }
}

/// NIST SP 800-38A Appendix F.1: four blocks under each key length.
const SP800_38A_PLAIN: &str = "6bc1bee22e409f96e93d7e117393172aae2d8a571e03ac9c9eb76fac45af8e51\
     30c81c46a35ce411e5fbc1191a0a52eff69f2445df4f9b17ad2b417be66c3710";
const SP800_38A: [(&str, &str); 3] = [
    (
        "2b7e151628aed2a6abf7158809cf4f3c",
        "3ad77bb40d7a3660a89ecaf32466ef97f5d3d58503b9699de785895a96fdbaaf\
         43b1cd7f598ece23881b00e3ed0306887b0c785e27e8ad3f8223207104725dd4",
    ),
    (
        "8e73b0f7da0e6452c810f32b809079e562f8ead2522c6b7b",
        "bd334f1d6e45f25ff712a214571fa5cc974104846d0ad3ad7734ecb3ecee4eef\
         ef7afd2270e2e60adce0ba2face6444e9a4b41ba738d6c72fb16691603c18e0e",
    ),
    (
        "603deb1015ca71be2b73aef0857d77811f352c073b6108d72d9810a30914dff4",
        "f3eed1bdb5d2a03c064b5a7e3db181f8591ccb10d410ed26dc5ba74a31362870\
         b6ed21b99ca6f4f9f153e7b1beafed1d23304b7a39f9f3ff067d8d8f9e24ecc7",
    ),
];

/// One key under any of the three key types, so a test can run over all
/// key lengths.
enum AnyAes {
    K128(Aes128),
    K192(Aes192),
    K256(Aes256),
}

impl AnyAes {
    fn new(key: &[u8], cpu: CpuFeatures) -> AnyAes {
        match key.len() {
            16 => AnyAes::K128(Aes128::new(key.try_into().unwrap(), cpu)),
            24 => AnyAes::K192(Aes192::new(key.try_into().unwrap(), cpu)),
            32 => AnyAes::K256(Aes256::new(key.try_into().unwrap(), cpu)),
            n => panic!("key length {n}"),
        }
    }
}

macro_rules! any {
    ($self:expr, $k:ident => $body:expr) => {
        match $self {
            AnyAes::K128($k) => $body,
            AnyAes::K192($k) => $body,
            AnyAes::K256($k) => $body,
        }
    };
}

impl AnyAes {
    fn is_hardware(&self) -> bool {
        any!(self, k => k.is_hardware())
    }
    fn encrypt_block(&self, b: &mut [u8; BLOCK_LEN]) {
        any!(self, k => k.encrypt_block(b));
    }
    fn decrypt_block(&self, b: &mut [u8; BLOCK_LEN]) {
        any!(self, k => k.decrypt_block(b));
    }
    fn encrypt_blocks(&self, b: &mut [[u8; BLOCK_LEN]]) {
        any!(self, k => k.encrypt_blocks(b));
    }
    fn decrypt_blocks(&self, b: &mut [[u8; BLOCK_LEN]]) {
        any!(self, k => k.decrypt_blocks(b));
    }
}

/// Whether the detected features select a hardware engine.
#[cfg(target_arch = "aarch64")]
pub(super) fn hardware() -> bool {
    AnyAes::new(&[0; 16], detected()).is_hardware()
}

fn blocks_of(hex_text: &str) -> Vec<[u8; BLOCK_LEN]> {
    let bytes = unhex(hex_text);
    let (blocks, rest) = bytes.as_chunks::<BLOCK_LEN>();
    assert!(rest.is_empty());
    blocks.to_vec()
}

/// The engines to test: the portable one always, and the one the CPU's
/// detected features select when that is a hardware engine.
fn engines(key: &[u8]) -> Vec<(&'static str, AnyAes)> {
    let mut v = vec![("portable", AnyAes::new(key, CpuFeatures::portable()))];
    assert!(!v[0].1.is_hardware());
    let detected = AnyAes::new(key, detected());
    assert_eq!(detected.is_hardware(), aes_hardware_detected());
    if detected.is_hardware() {
        v.push(("hardware", detected));
    }
    v
}

#[test]
fn known_answers_in_both_directions() {
    let mut ran = Vec::new();
    for (key, plain, cipher) in FIPS197
        .iter()
        .map(|&(k, c)| (k, PLAIN, c))
        .chain(SP800_38A.iter().map(|&(k, c)| (k, SP800_38A_PLAIN, c)))
    {
        let (plain, cipher) = (blocks_of(plain), blocks_of(cipher));
        for (name, aes) in engines(&unhex(key)) {
            let mut b = plain.clone();
            aes.encrypt_blocks(&mut b);
            assert_eq!(b, cipher, "{name} encrypt_blocks, key {key}");
            aes.decrypt_blocks(&mut b);
            assert_eq!(b, plain, "{name} decrypt_blocks, key {key}");
            for (p, c) in plain.iter().zip(&cipher) {
                let mut one = *p;
                aes.encrypt_block(&mut one);
                assert_eq!(one, *c, "{name} encrypt_block, key {key}");
                aes.decrypt_block(&mut one);
                assert_eq!(one, *p, "{name} decrypt_block, key {key}");
            }
            ran.push(name);
        }
    }
    std::println!(
        "aes known answers: portable x{}, hardware x{}",
        ran.iter().filter(|n| **n == "portable").count(),
        ran.iter().filter(|n| **n == "hardware").count()
    );
}

/// Every block count from none to nine: full groups of four, the one to
/// three blocks left over, and nothing at all. The slice methods must
/// agree with the single-block ones, the engines with each other, and
/// decryption must give the input back.
#[test]
fn any_number_of_blocks_on_every_engine() {
    let mut s = 0x243f_6a88_85a3_08d3u64;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    for key_len in [16, 24, 32] {
        for _ in 0..40 {
            let key: Vec<u8> = (0..key_len).map(|_| next() as u8).collect();
            let engines = engines(&key);
            for n in 0..=9 {
                let plain: Vec<[u8; BLOCK_LEN]> = (0..n)
                    .map(|_| core::array::from_fn(|_| next() as u8))
                    .collect();
                let mut want = plain.clone();
                for b in &mut want {
                    engines[0].1.encrypt_block(b);
                }
                for (name, aes) in &engines {
                    let mut got = plain.clone();
                    aes.encrypt_blocks(&mut got);
                    assert_eq!(got, want, "{name} encrypts {n} blocks, {key_len}-byte key");
                    let mut singly = got.clone();
                    aes.decrypt_blocks(&mut got);
                    assert_eq!(got, plain, "{name} decrypts {n} blocks, {key_len}-byte key");
                    for b in &mut singly {
                        aes.decrypt_block(b);
                    }
                    assert_eq!(singly, plain, "{name} decrypts singly, {key_len}-byte key");
                }
            }
        }
    }
}

#[test]
fn debug_prints_the_type_name_only() {
    let key = Aes128::new(&[0x77; 16], CpuFeatures::portable());
    assert_eq!(std::format!("{key:?}"), "Aes128");
    assert_eq!(std::format!("{:?}", key.clone()), "Aes128");
}
