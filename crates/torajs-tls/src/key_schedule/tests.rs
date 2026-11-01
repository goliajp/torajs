extern crate std;

use std::vec::Vec;

use torajs_crypto::Digest;
use torajs_crypto::hkdf::Hkdf;
use torajs_crypto::sha2::{Sha256, Sha384};

use super::secret::hkdf_label;
use super::{EarlySecret, HashAlgorithm, Secret};

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn joined(len: usize, label: &[u8], context: &[u8]) -> Vec<u8> {
    hkdf_label(len, label, context)
        .iter()
        .flatten()
        .copied()
        .collect()
}

/// The `info` strings RFC 8448 §3 prints for each expansion.
#[test]
fn hkdf_labels_match_the_trace() {
    let empty_hash = Sha256::digest(b"");
    let hello_hash = unhex("860c06edc07858ee8e78f0e7428c58edd6b43f2ca3e6e95f02ed063cf0e1cad8");
    let cases: [(usize, &[u8], &[u8], &str); 5] = [
        (
            32,
            b"derived",
            &empty_hash,
            "00200d746c733133206465726976656420e3b0c44298fc1c149afbf4c8996fb924\
             27ae41e4649b934ca495991b7852b855",
        ),
        (
            32,
            b"c hs traffic",
            &hello_hash,
            "002012746c7331332063206873207472616666696320860c06edc07858ee8e78f0e7\
             428c58edd6b43f2ca3e6e95f02ed063cf0e1cad8",
        ),
        (16, b"key", b"", "001009746c733133206b657900"),
        (12, b"iv", b"", "000c08746c73313320697600"),
        (32, b"finished", b"", "00200e746c7331332066696e697368656400"),
    ];
    for (len, label, context, info) in cases {
        assert_eq!(joined(len, label, context), unhex(info));
    }
}

/// The two `derived` salts of RFC 8448 §3.
#[test]
fn derived_salts_match_the_trace() {
    let empty_hash = Sha256::digest(b"");
    let early = EarlySecret::<Sha256>::new();
    assert_eq!(
        early.0.derive(b"derived", &empty_hash).as_bytes(),
        unhex("6f2615a108c702c5678f54fc9dbab69716c076189c48250cebeac3576c3611ba")
    );
    let hs = early.into_handshake_secret(&unhex(
        "8bd4054fb55b9d63fdfbacf9f04b9f0d35e6d63f537563efd46272900f89492d",
    ));
    assert_eq!(
        hs.0.derive(b"derived", &empty_hash).as_bytes(),
        unhex("43de77e0c77713859a944db9db2590b53190a65b3ee2e4f12dd7a0bb7ce254b4")
    );
}

/// `expand_label` computes only the first HKDF-Expand block; for every
/// length it can be asked for, that equals full HKDF-Expand.
fn single_block_equals_hkdf<H: HashAlgorithm>() {
    let secret = Secret::<H>::extract(b"salt", b"input keying material");
    let context = H::digest(b"context");
    let hkdf = Hkdf::<H>::from_prk(secret.as_bytes()).unwrap();
    for len in 0..=H::OUTPUT_LEN {
        let mut ours = [0u8; super::MAX_HASH_LEN];
        secret.expand_label(b"test", context.as_ref(), &mut ours[..len]);
        let mut theirs = [0u8; super::MAX_HASH_LEN];
        let info = joined(len, b"test", context.as_ref());
        hkdf.expand(&info, &mut theirs[..len]).unwrap();
        assert_eq!(ours[..len], theirs[..len], "{len}");
    }
}

#[test]
fn expand_label_is_hkdf_expand() {
    single_block_equals_hkdf::<Sha256>();
    single_block_equals_hkdf::<Sha384>();
}

#[test]
fn secrets_are_hash_length() {
    assert_eq!(EarlySecret::<Sha256>::new().as_bytes().len(), 32);
    assert_eq!(EarlySecret::<Sha384>::new().as_bytes().len(), 48);
    assert_eq!(
        EarlySecret::<Sha256>::default().as_bytes(),
        EarlySecret::<Sha256>::new().as_bytes()
    );
}
