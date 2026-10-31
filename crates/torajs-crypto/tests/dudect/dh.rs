//! Diffie-Hellman under a secret scalar.

use std::hint::black_box;

use torajs_crypto::x25519::x25519;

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
