//! Project Wycheproof RSASSA-PKCS1-v1_5 verification vectors (tests/data,
//! Apache-2.0): 2048, 3072 and 4096-bit keys with SHA-256, SHA-384 and
//! SHA-512.
//!
//! The runner counts the tests against `numberOfTests` and checks the
//! valid / acceptable / invalid split of each file, so a parser that
//! silently skips a group fails.

mod json;

use json::{Json, unhex};
use torajs_crypto::Digest;
use torajs_crypto::rsa::{InvalidSignature, PublicKey};
use torajs_crypto::sha2::{Sha256, Sha384, Sha512};

fn load(name: &str) -> Json {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    Json::parse(&std::fs::read_to_string(&path).expect("read vector file"))
}

fn has_flag(t: &Json, flag: &str) -> bool {
    t.get("flags").arr().iter().any(|f| f.str() == flag)
}

/// Runs one file and returns the valid, acceptable and invalid counts and
/// the number of signatures whose length is not the modulus length.
fn run<D: Digest>(bits: usize, sha: &str) -> ([usize; 3], usize) {
    let file = format!(
        "rsa_signature_{bits}_{}_test.json",
        sha.replace('-', "").to_lowercase()
    );
    let doc = load(&file);
    let mut counts = [0usize; 3];
    let mut wrong_len = 0;
    let mut ran = 0;
    for group in doc.get("testGroups").arr() {
        assert_eq!(group.get("type").str(), "RsassaPkcs1Verify", "{file}");
        assert_eq!(group.get("sha").str(), sha, "{file}");
        assert_eq!(group.get("keySize").num() as usize, bits, "{file}");
        let pk = group.get("publicKey");
        // the modulus carries a leading zero byte, which new() ignores
        let key = PublicKey::new(
            &unhex(pk.get("modulus").str()),
            &unhex(pk.get("publicExponent").str()),
        )
        .unwrap_or_else(|e| panic!("{file}: public key: {e}"));
        assert_eq!(key.modulus_len(), bits / 8, "{file}");
        for t in group.get("tests").arr() {
            let id = t.get("tcId").num();
            let digest = D::digest(&unhex(t.get("msg").str()));
            let sig = unhex(t.get("sig").str());
            if sig.len() != key.modulus_len() {
                wrong_len += 1;
            }
            let verdict = key.verify_pkcs1v15::<D>(&digest, &sig);
            match t.get("result").str() {
                "valid" => {
                    assert_eq!(verdict, Ok(()), "{file} #{id}");
                    counts[0] += 1;
                }
                "acceptable" => {
                    // only DigestInfo without the NULL parameters; the whole
                    // encoded message is compared, so it is rejected
                    assert!(has_flag(t, "MissingNull"), "{file} #{id}");
                    assert_eq!(verdict, Err(InvalidSignature), "{file} #{id}");
                    counts[1] += 1;
                }
                "invalid" => {
                    assert_eq!(verdict, Err(InvalidSignature), "{file} #{id}");
                    counts[2] += 1;
                }
                other => panic!("{file} #{id}: unexpected result {other}"),
            }
            ran += 1;
        }
    }
    assert_eq!(ran, doc.get("numberOfTests").num() as usize, "{file}");
    (counts, wrong_len)
}

#[test]
fn rsa_2048_sha256() {
    assert_eq!(run::<Sha256>(2048, "SHA-256"), ([9, 1, 249], 2));
}

#[test]
fn rsa_2048_sha384() {
    assert_eq!(run::<Sha384>(2048, "SHA-384"), ([7, 1, 250], 2));
}

#[test]
fn rsa_2048_sha512() {
    assert_eq!(run::<Sha512>(2048, "SHA-512"), ([8, 1, 250], 2));
}

#[test]
fn rsa_3072_sha256() {
    assert_eq!(run::<Sha256>(3072, "SHA-256"), ([8, 1, 250], 2));
}

#[test]
fn rsa_3072_sha384() {
    assert_eq!(run::<Sha384>(3072, "SHA-384"), ([7, 1, 251], 2));
}

#[test]
fn rsa_3072_sha512() {
    assert_eq!(run::<Sha512>(3072, "SHA-512"), ([8, 1, 251], 2));
}

#[test]
fn rsa_4096_sha256() {
    assert_eq!(run::<Sha256>(4096, "SHA-256"), ([7, 1, 250], 2));
}

#[test]
fn rsa_4096_sha384() {
    assert_eq!(run::<Sha384>(4096, "SHA-384"), ([7, 1, 251], 2));
}

#[test]
fn rsa_4096_sha512() {
    assert_eq!(run::<Sha512>(4096, "SHA-512"), ([7, 1, 251], 2));
}
