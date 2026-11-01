//! Diffie-Hellman under a secret scalar.

use std::hint::black_box;

use torajs_crypto::x25519::x25519;
use torajs_crypto::{p256, p384};

use crate::harness::{Rng, assert_ct, run};

/// X25519 under a secret scalar: class 0 a fixed scalar, class 1 a random
/// one, both against the same public key.
#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn x25519_scalar() {
    let mut peer = [0u8; 32];
    Rng(7).fill(&mut peer);
    let mut fixed = [0u8; 32];
    Rng(42).fill(&mut fixed);
    assert_ct(run::<32>(
        "x25519-scalar",
        |class, rng, buf| {
            if class == 0 {
                *buf = fixed;
            } else {
                rng.fill(buf);
            }
        },
        |k| {
            black_box(x25519(k, &peer).unwrap());
        },
    ));
}

/// P-256 Diffie-Hellman under a secret key: class 0 a fixed private key,
/// class 1 a random one, both against the same peer public key. Decoding
/// the key is timed too; it runs the range check every time.
#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn p256_scalar() {
    let key = |rng: &mut Rng| loop {
        let mut b = [0u8; 32];
        rng.fill(&mut b);
        if p256::SecretKey::from_bytes(&b).is_ok() {
            return b;
        }
    };
    let peer = p256::SecretKey::from_bytes(&key(&mut Rng(7)))
        .unwrap()
        .public_key();
    let fixed = key(&mut Rng(42));
    assert_ct(run::<32>(
        "p256-scalar",
        |class, rng, buf| *buf = if class == 0 { fixed } else { key(rng) },
        |k| {
            let secret = p256::SecretKey::from_bytes(k).unwrap();
            black_box(secret.agree(&peer));
        },
    ));
}

/// P-256 key generation, the fixed-base multiplication through the
/// precomputed table: class 0 a fixed private key, class 1 a random one.
/// Decoding the key is timed too.
#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn p256_keygen() {
    let key = |rng: &mut Rng| loop {
        let mut b = [0u8; 32];
        rng.fill(&mut b);
        if p256::SecretKey::from_bytes(&b).is_ok() {
            return b;
        }
    };
    let fixed = key(&mut Rng(42));
    assert_ct(run::<32>(
        "p256-keygen",
        |class, rng, buf| *buf = if class == 0 { fixed } else { key(rng) },
        |k| {
            let secret = p256::SecretKey::from_bytes(k).unwrap();
            black_box(secret.public_key());
        },
    ));
}

/// P-384 Diffie-Hellman under a secret key, the same shape as
/// [`p256_scalar`].
#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn p384_scalar() {
    let key = |rng: &mut Rng| loop {
        let mut b = [0u8; 48];
        rng.fill(&mut b);
        if p384::SecretKey::from_bytes(&b).is_ok() {
            return b;
        }
    };
    let peer = p384::SecretKey::from_bytes(&key(&mut Rng(7)))
        .unwrap()
        .public_key();
    let fixed = key(&mut Rng(42));
    assert_ct(run::<48>(
        "p384-scalar",
        |class, rng, buf| *buf = if class == 0 { fixed } else { key(rng) },
        |k| {
            let secret = p384::SecretKey::from_bytes(k).unwrap();
            black_box(secret.agree(&peer));
        },
    ));
}

/// P-384 key generation through the generator table, the same shape as
/// [`p256_keygen`].
#[test]
#[ignore = "timing measurement; run on an idle machine"]
fn p384_keygen() {
    let key = |rng: &mut Rng| loop {
        let mut b = [0u8; 48];
        rng.fill(&mut b);
        if p384::SecretKey::from_bytes(&b).is_ok() {
            return b;
        }
    };
    let fixed = key(&mut Rng(42));
    assert_ct(run::<48>(
        "p384-keygen",
        |class, rng, buf| *buf = if class == 0 { fixed } else { key(rng) },
        |k| {
            let secret = p384::SecretKey::from_bytes(k).unwrap();
            black_box(secret.public_key());
        },
    ));
}
