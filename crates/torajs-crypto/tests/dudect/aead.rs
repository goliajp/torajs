//! The AEADs: tag checks, sealing secret data, and key setup.

use std::hint::black_box;

use torajs_crypto::Aead;
use torajs_crypto::chacha20poly1305::ChaCha20Poly1305;
use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::gcm::Aes128Gcm;

use crate::harness::{Rng, assert_ct, portable, run};

const LEN: usize = 64;
/// Long enough to reach the multi-block loops of the AEADs.
const BULK: usize = 1024;

/// The tag-check failure path of `open`: class 0 is a tag that matches in
/// every byte but the last, class 1 a random tag. An early-exit comparison
/// would take longer on class 0.
fn open_fail<K: Aead>(name: &str, key: &K) -> f64 {
    let nonce = [5u8; 12];
    let mut sealed = [0x33u8; LEN];
    let good = key.seal(&nonce, b"", &mut sealed).unwrap();
    // the input buffer carries the tag in its first 16 bytes
    run::<LEN>(
        name,
        |class, rng, buf| {
            if class == 0 {
                buf[..16].copy_from_slice(&good);
                buf[15] ^= 1;
            } else {
                rng.fill(&mut buf[..16]);
            }
        },
        |x| {
            let tag: [u8; 16] = x[..16].try_into().unwrap();
            let mut ct = sealed;
            assert!(key.open(&nonce, b"", &mut ct, &tag).is_err());
        },
    )
}

/// Sealing `L` bytes of secret data: class 0 a fixed buffer (all zeros,
/// or fixed random-looking bytes), class 1 random bytes.
fn seal_data<const L: usize, K: Aead>(name: &str, key: &K, zero: bool) -> f64 {
    let nonce = [6u8; 12];
    let mut fixed = [0u8; L];
    if !zero {
        Rng(42).fill(&mut fixed);
    }
    run::<L>(
        name,
        |class, rng, buf| {
            if class == 0 {
                *buf = fixed;
            } else {
                rng.fill(buf);
            }
        },
        |buf| {
            black_box(key.seal(&nonce, b"", buf).unwrap());
        },
    )
}

/// [`seal_data`] at 64 bytes, which stays on the single-block code, and
/// at 1 KiB, which reaches the multi-block loops; all four checks run
/// before the largest |t| is returned.
fn seal_checks<K: Aead>(name: &str, key: &K) -> f64 {
    [
        seal_data::<LEN, _>(name, key, false),
        seal_data::<LEN, _>(&format!("{name}-zero"), key, true),
        seal_data::<BULK, _>(&format!("{name}-1k"), key, false),
        seal_data::<BULK, _>(&format!("{name}-1k-zero"), key, true),
    ]
    .into_iter()
    .fold(0.0, f64::max)
}

/// Key setup and sealing under a secret key: class 0 a fixed key, class 1
/// a random key. The first `key_len` bytes of the input are the key.
fn seal_key<K: Aead>(name: &str, key_len: usize, new: impl Fn(&[u8]) -> K) -> f64 {
    let nonce = [8u8; 12];
    run::<LEN>(
        name,
        |class, rng, buf| {
            if class == 0 {
                buf[..key_len].fill(0x5c);
            } else {
                rng.fill(&mut buf[..key_len]);
            }
        },
        |x| {
            let key = new(&x[..key_len]);
            let mut msg = [0x33u8; LEN];
            black_box(key.seal(&nonce, b"", &mut msg).unwrap());
        },
    )
}

#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn gcm_open_tag_check_portable() {
    let key = Aes128Gcm::new(&[0x11; 16], portable());
    assert_ct(open_fail("gcm-open-portable", &key));
}

#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn gcm_open_tag_check_compile_time() {
    let key = Aes128Gcm::new(&[0x11; 16], CpuFeatures::compile_time());
    assert_ct(open_fail("gcm-open-hw", &key));
}

#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn chacha_open_tag_check_portable() {
    let key = ChaCha20Poly1305::new(&[0x22; 32], portable());
    assert_ct(open_fail("chacha-open-portable", &key));
}

#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn chacha_open_tag_check_compile_time() {
    let key = ChaCha20Poly1305::new(&[0x22; 32], CpuFeatures::compile_time());
    assert_ct(open_fail("chacha-open-hw", &key));
}

#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn gcm_seal_data_portable() {
    let key = Aes128Gcm::new(&[0x11; 16], portable());
    assert_ct(seal_checks("gcm-seal-portable", &key));
}

#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn gcm_seal_data_compile_time() {
    let key = Aes128Gcm::new(&[0x11; 16], CpuFeatures::compile_time());
    assert_ct(seal_checks("gcm-seal-hw", &key));
}

#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn chacha_seal_data_portable() {
    let key = ChaCha20Poly1305::new(&[0x22; 32], portable());
    assert_ct(seal_checks("chacha-seal-portable", &key));
}

#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn chacha_seal_data_compile_time() {
    let key = ChaCha20Poly1305::new(&[0x22; 32], CpuFeatures::compile_time());
    assert_ct(seal_checks("chacha-seal-hw", &key));
}

#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn gcm_key_portable() {
    assert_ct(seal_key("gcm-key-portable", 16, |k| {
        Aes128Gcm::new(k.try_into().unwrap(), portable())
    }));
}

#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn chacha_key() {
    assert_ct(seal_key("chacha-key", 32, |k| {
        ChaCha20Poly1305::new(k.try_into().unwrap(), CpuFeatures::compile_time())
    }));
}
