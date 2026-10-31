//! Project Wycheproof RSASSA-PSS verification vectors (tests/data,
//! Apache-2.0): 2048, 3072 and 4096-bit keys, MGF1 over the message hash,
//! salt lengths from 0 to 64 bytes. The `_params_` files (parameters in the
//! key encoding) and the ones whose mask hash differs from the message hash
//! are out of scope.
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

/// Runs one file and returns its valid, acceptable and invalid counts.
fn run<D: Digest>(bits: usize, sha: &str, salt_len: usize) -> [usize; 3] {
    let file = format!(
        "rsa_pss_{bits}_{}_mgf1_{salt_len}_test.json",
        sha.replace('-', "").to_lowercase()
    );
    let doc = load(&file);
    let mut counts = [0usize; 3];
    let mut ran = 0;
    for group in doc.get("testGroups").arr() {
        assert_eq!(group.get("type").str(), "RsassaPssVerify", "{file}");
        assert_eq!(group.get("sha").str(), sha, "{file}");
        assert_eq!(group.get("mgf").str(), "MGF1", "{file}");
        assert_eq!(group.get("mgfSha").str(), sha, "{file}");
        assert_eq!(group.get("keySize").num() as usize, bits, "{file}");
        let s_len = group.get("sLen").num() as usize;
        assert_eq!(s_len, salt_len, "{file}");
        let pk = group.get("publicKey");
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
            let verdict = key.verify_pss::<D>(&digest, s_len, &sig);
            match t.get("result").str() {
                "valid" => {
                    assert_eq!(verdict, Ok(()), "{file} #{id}");
                    counts[0] += 1;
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
    counts
}

#[test]
fn pss_2048_sha256_salt_0() {
    assert_eq!(run::<Sha256>(2048, "SHA-256", 0), [61, 0, 42]);
}

#[test]
fn pss_2048_sha256_salt_32() {
    assert_eq!(run::<Sha256>(2048, "SHA-256", 32), [63, 0, 45]);
}

#[test]
fn pss_2048_sha384_salt_48() {
    assert_eq!(run::<Sha384>(2048, "SHA-384", 48), [95, 0, 46]);
}

#[test]
fn pss_3072_sha256_salt_32() {
    assert_eq!(run::<Sha256>(3072, "SHA-256", 32), [63, 0, 45]);
}

#[test]
fn pss_4096_sha256_salt_32() {
    assert_eq!(run::<Sha256>(4096, "SHA-256", 32), [63, 0, 45]);
}

#[test]
fn pss_4096_sha384_salt_48() {
    assert_eq!(run::<Sha384>(4096, "SHA-384", 48), [95, 0, 46]);
}

#[test]
fn pss_4096_sha512_salt_32() {
    assert_eq!(run::<Sha512>(4096, "SHA-512", 32), [132, 0, 45]);
}

#[test]
fn pss_4096_sha512_salt_64() {
    assert_eq!(run::<Sha512>(4096, "SHA-512", 64), [132, 0, 47]);
}
