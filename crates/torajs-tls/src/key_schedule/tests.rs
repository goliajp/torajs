extern crate std;

use std::vec::Vec;

use torajs_crypto::Digest;
use torajs_crypto::hkdf::Hkdf;
use torajs_crypto::sha2::{Sha256, Sha384};

use super::secret::{Label, hkdf_label};
use super::{EarlySecret, HashAlgorithm, Secret, labels};

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn joined<H: HashAlgorithm>(len: u16, label: &Label, context: Option<&H::Output>) -> Vec<u8> {
    hkdf_label::<H>(&len.to_be_bytes(), label, context)
        .iter()
        .flat_map(|part| part.iter())
        .copied()
        .collect()
}

/// The `info` strings RFC 8448 §3 prints for each expansion.
#[test]
fn hkdf_labels_match_the_trace() {
    let empty_hash = Sha256::digest(b"");
    let hello_hash: [u8; 32] =
        unhex("860c06edc07858ee8e78f0e7428c58edd6b43f2ca3e6e95f02ed063cf0e1cad8")
            .try_into()
            .unwrap();
    let cases: [(u16, &Label, Option<&[u8; 32]>, &str); 5] = [
        (
            32,
            &labels::DERIVED,
            Some(&empty_hash),
            "00200d746c733133206465726976656420e3b0c44298fc1c149afbf4c8996fb924\
             27ae41e4649b934ca495991b7852b855",
        ),
        (
            32,
            &labels::C_HS_TRAFFIC,
            Some(&hello_hash),
            "002012746c7331332063206873207472616666696320860c06edc07858ee8e78f0e7\
             428c58edd6b43f2ca3e6e95f02ed063cf0e1cad8",
        ),
        (16, &labels::KEY, None, "001009746c733133206b657900"),
        (12, &labels::IV, None, "000c08746c73313320697600"),
        (
            32,
            &labels::FINISHED,
            None,
            "00200e746c7331332066696e697368656400",
        ),
    ];
    for (len, label, context, info) in cases {
        assert_eq!(joined::<Sha256>(len, label, context), unhex(info));
    }
}

/// The two `derived` salts of RFC 8448 §3.
#[test]
fn derived_salts_match_the_trace() {
    let empty_hash = Sha256::digest(b"");
    let early = EarlySecret::<Sha256>::new();
    assert_eq!(
        early.0.derive(&labels::DERIVED, &empty_hash).as_bytes(),
        unhex("6f2615a108c702c5678f54fc9dbab69716c076189c48250cebeac3576c3611ba")
    );
    let hs = early.into_handshake_secret(&unhex(
        "8bd4054fb55b9d63fdfbacf9f04b9f0d35e6d63f537563efd46272900f89492d",
    ));
    assert_eq!(
        hs.0.derive(&labels::DERIVED, &empty_hash).as_bytes(),
        unhex("43de77e0c77713859a944db9db2590b53190a65b3ee2e4f12dd7a0bb7ce254b4")
    );
}

/// One output length of `expand_label` against full HKDF-Expand.
fn check_len<H: HashAlgorithm, const N: usize>(secret: &Secret<H>, hkdf: &Hkdf<H>) {
    let mut ours = [0u8; N];
    secret.expand_label(&labels::TEST, &mut ours);
    let mut theirs = [0u8; N];
    let info = joined::<H>(N as u16, &labels::TEST, None);
    hkdf.expand(&info, &mut theirs).unwrap();
    assert_eq!(ours, theirs, "{N}");
}

/// `expand_label` and `expand_label_secret` compute one HKDF-Expand
/// block; for every length they are used with, that equals full
/// HKDF-Expand.
fn single_block_equals_hkdf<H: HashAlgorithm>() {
    let secret = Secret::<H>::extract(b"salt", b"input keying material");
    let hkdf = Hkdf::<H>::from_prk(secret.as_bytes()).unwrap();
    check_len::<H, 0>(&secret, &hkdf);
    check_len::<H, 12>(&secret, &hkdf);
    check_len::<H, 16>(&secret, &hkdf);
    check_len::<H, 32>(&secret, &hkdf);

    let context = H::digest(b"context");
    let full = secret.expand_label_secret(&labels::TEST, Some(&context));
    let info = joined::<H>(H::OUTPUT_LEN as u16, &labels::TEST, Some(&context));
    let mut theirs = [0u8; super::MAX_HASH_LEN];
    hkdf.expand(&info, &mut theirs[..H::OUTPUT_LEN]).unwrap();
    assert_eq!(full.as_bytes(), &theirs[..H::OUTPUT_LEN]);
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
