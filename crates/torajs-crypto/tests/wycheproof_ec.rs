//! Project Wycheproof vectors for the NIST curves (tests/data, Apache-2.0).
//!
//! The runner counts the tests against `numberOfTests`, so a parser that
//! silently skips a group fails.

mod json;

use json::{Json, unhex};
use torajs_crypto::p256::{ELEMENT_LEN, InvalidPublicKey, PublicKey, SecretKey};

fn load(name: &str) -> Json {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    Json::parse(&std::fs::read_to_string(&path).expect("read vector file"))
}

/// The private keys are minimal-length two's complement integers (33 bytes
/// with a leading zero, or shorter than 32): left-pad or strip to 32.
fn scalar(hex: &str) -> [u8; ELEMENT_LEN] {
    let v = unhex(hex);
    let mut out = [0u8; ELEMENT_LEN];
    if v.len() > ELEMENT_LEN {
        let (lead, rest) = v.split_at(v.len() - ELEMENT_LEN);
        assert!(lead.iter().all(|&b| b == 0), "private key too long");
        out.copy_from_slice(rest);
    } else {
        out[ELEMENT_LEN - v.len()..].copy_from_slice(&v);
    }
    out
}

#[test]
fn ecdh_p256_ecpoint_vectors() {
    let file = "ecdh_secp256r1_ecpoint_test.json";
    let doc = load(file);
    // valid, acceptable, invalid
    let mut counts = [0usize; 3];
    let mut ran = 0;
    for group in doc.get("testGroups").arr() {
        assert_eq!(group.get("curve").str(), "secp256r1", "{file}: curve");
        assert_eq!(group.get("encoding").str(), "ecpoint", "{file}: encoding");
        for t in group.get("tests").arr() {
            let id = t.get("tcId").num();
            let key = SecretKey::from_bytes(&scalar(t.get("private").str()))
                .unwrap_or_else(|e| panic!("#{id}: private key: {e}"));
            let public = PublicKey::from_sec1(&unhex(t.get("public").str()));
            let shared = unhex(t.get("shared").str());
            let slot = match t.get("result").str() {
                "valid" => 0,
                "acceptable" => 1,
                "invalid" => 2,
                other => panic!("#{id}: unexpected result {other}"),
            };
            if slot == 2 {
                assert_eq!(public, Err(InvalidPublicKey), "#{id}");
            } else {
                let peer = public.unwrap_or_else(|e| panic!("#{id}: public key: {e}"));
                assert_eq!(key.agree(&peer).as_bytes()[..], shared[..], "#{id}");
            }
            counts[slot] += 1;
            ran += 1;
        }
    }
    assert_eq!(ran, doc.get("numberOfTests").num() as usize, "{file}");
    assert_eq!(counts, [330, 1, 24]);
}
