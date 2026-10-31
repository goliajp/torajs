//! ECDSA signing under a secret key.

use std::hint::black_box;

use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_crypto::sha2::{sha256, sha384};
use torajs_crypto::{p256, p384};

use crate::harness::{Rng, assert_ct, run};

/// Hands out the same bytes every call, so a fixed key also signs with a
/// fixed nonce and the two classes differ in the key and the nonce both.
struct Constant;

impl EntropySource for Constant {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        buf.fill(0x5a);
        Ok(())
    }
}

/// P-256 ECDSA signing of one digest: class 0 a fixed private key, class 1
/// a random one. Decoding the key is timed too, as in `p256_scalar`.
#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn p256_sign() {
    let key = |rng: &mut Rng| loop {
        let mut b = [0u8; 32];
        rng.fill(&mut b);
        if p256::SecretKey::from_bytes(&b).is_ok() {
            return b;
        }
    };
    let digest = sha256(b"dudect");
    let fixed = key(&mut Rng(42));
    assert_ct(run::<32>(
        "p256-sign",
        |class, rng, buf| *buf = if class == 0 { fixed } else { key(rng) },
        |k| {
            let secret = p256::SecretKey::from_bytes(k).unwrap();
            black_box(secret.sign(&digest, &mut Constant).unwrap());
        },
    ));
}

/// P-384 ECDSA signing of one digest, as in `p256_sign`.
#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn p384_sign() {
    let key = |rng: &mut Rng| loop {
        let mut b = [0u8; 48];
        rng.fill(&mut b);
        if p384::SecretKey::from_bytes(&b).is_ok() {
            return b;
        }
    };
    let digest = sha384(b"dudect");
    let fixed = key(&mut Rng(42));
    assert_ct(run::<48>(
        "p384-sign",
        |class, rng, buf| *buf = if class == 0 { fixed } else { key(rng) },
        |k| {
            let secret = p384::SecretKey::from_bytes(k).unwrap();
            black_box(secret.sign(&digest, &mut Constant).unwrap());
        },
    ));
}
