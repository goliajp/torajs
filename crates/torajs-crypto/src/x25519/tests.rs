use super::*;
use crate::testutil::{hex, unhex};
use std::string::String;

fn arr(s: &str) -> [u8; KEY_LEN] {
    unhex(s).try_into().unwrap()
}

/// RFC 7748 §5.2, the two single-call test vectors.
#[test]
fn rfc7748_vectors() {
    let cases = [
        (
            "a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4",
            "e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c",
            "c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552",
        ),
        (
            "4b66e9d4d1b4673c5ad22691957d6af5c11b6421e0ea01d42ca4169e7918ba0d",
            "e5210f12786811d3f4b7959d0538ae2c31dbe7106fc03c3efc4cd549c715a493",
            "95cbde9476e8907d7aade45cb4b873f88b595a68799fa152e6f8f7647aac7957",
        ),
    ];
    for (scalar, u, want) in cases {
        let out = x25519(&arr(scalar), &arr(u)).unwrap();
        assert_eq!(hex(&out), want);
    }
}

/// RFC 7748 §5.2, the iterated test: k and u start as 9, then each step
/// sets u to the old k and k to x25519(k, u).
fn iterate(n: u32) -> String {
    let (mut k, mut u) = (BASE_POINT, BASE_POINT);
    for _ in 0..n {
        let r = x25519(&k, &u).unwrap();
        u = k;
        k = r;
    }
    hex(&k)
}

#[test]
fn rfc7748_iterated_1_and_1000() {
    assert_eq!(
        iterate(1),
        "422c8e7a6227d7bca1350b3e2bb7279f7897b87bb6854b783c60e80311ae3079"
    );
    assert_eq!(
        iterate(1000),
        "684cf59ba83309552800ef566f2f4d3c1c3887c49360e3875f2eb94d99532c51"
    );
}

#[test]
#[ignore = "one million ladder runs; several minutes in release"]
fn rfc7748_iterated_1000000() {
    assert_eq!(
        iterate(1_000_000),
        "7c3911e0ab2586fd864497297e575e6f3bc601c0883c30df5f4dd2d24f665424"
    );
}

/// RFC 7748 §6.1, the Diffie-Hellman example.
#[test]
fn rfc7748_alice_bob() {
    let alice = SecretKey::from_bytes(arr(
        "77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a",
    ));
    let bob = SecretKey::from_bytes(arr(
        "5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb",
    ));
    let alice_pub = alice.public_key();
    let bob_pub = bob.public_key();
    assert_eq!(
        hex(alice_pub.as_bytes()),
        "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a"
    );
    assert_eq!(
        hex(bob_pub.as_bytes()),
        "de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f"
    );
    let want = "4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742";
    assert_eq!(hex(alice.agree(&bob_pub).unwrap().as_bytes()), want);
    assert_eq!(hex(bob.agree(&alice_pub).unwrap().as_bytes()), want);
}

#[test]
fn low_order_points_are_rejected() {
    let key = SecretKey::from_bytes([0x42; KEY_LEN]);
    // u = 0 and u = 1 have order 2 and 4; p + 1 is 1 in non-canonical form
    let mut one = [0u8; KEY_LEN];
    one[0] = 1;
    let mut p_plus_1 = [0xff; KEY_LEN];
    p_plus_1[0] = 0xee;
    p_plus_1[31] = 0x7f;
    for u in [[0; KEY_LEN], one, p_plus_1] {
        assert_eq!(
            key.agree(&PublicKey::from(u)).map(|_| ()),
            Err(LowOrderPoint)
        );
        assert_eq!(x25519(&[0x42; KEY_LEN], &u), Err(LowOrderPoint));
    }
}

struct Fixed(u8, bool);

impl EntropySource for Fixed {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        if self.1 {
            return Err(EntropyError);
        }
        buf.fill(self.0);
        Ok(())
    }
}

#[test]
fn generate_and_debug() {
    let key = SecretKey::generate(&mut Fixed(0x42, false)).unwrap();
    assert_eq!(
        *key.public_key().as_bytes(),
        x25519(&[0x42; KEY_LEN], &BASE_POINT).unwrap()
    );
    assert!(SecretKey::generate(&mut Fixed(0, true)).is_err());
    assert_eq!(std::format!("{key:?}"), "SecretKey");
    let shared = key.agree(&key.public_key()).unwrap();
    assert_eq!(std::format!("{shared:?}"), "SharedSecret");
    assert_eq!(
        std::format!("{LowOrderPoint}"),
        "X25519 public key is a low-order point"
    );
    let public = std::format!("{:?}", PublicKey::from([0xab; KEY_LEN]));
    assert_eq!(public, std::format!("PublicKey({})", "ab".repeat(KEY_LEN)));
}
