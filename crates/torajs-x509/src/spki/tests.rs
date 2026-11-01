//! Project Wycheproof `ecdh_secp256r1_test.json` (tests/data, Apache-2.0):
//! peer keys as DER `SubjectPublicKeyInfo`. A key the parser accepts must
//! give the expected shared secret; `valid` keys must be accepted,
//! `invalid` ones and every BER-but-not-DER (`InvalidAsn`) one refused.

#[path = "../../tests/json/mod.rs"]
mod json;

use std::borrow::ToOwned;
use std::collections::BTreeMap;
use std::println;
use std::string::String;
use std::vec::Vec;

use json::{Json, unhex};
use torajs_crypto::p256;

use super::{PublicKey, parse};

fn secret(hex: &str) -> p256::SecretKey {
    let v = unhex(hex);
    let v = &v[v.iter().position(|&b| b != 0).unwrap_or(v.len())..];
    let mut d = [0u8; 32];
    d[32 - v.len()..].copy_from_slice(v);
    p256::SecretKey::from_bytes(&d).expect("private key")
}

#[test]
fn wycheproof_ecdh_p256_spki() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/ecdh_secp256r1_test.json"
    );
    let doc = Json::parse(&std::fs::read_to_string(path).expect("read vector file"));
    // (result, flag) -> [accepted, refused]
    let mut tally: BTreeMap<(String, String), [usize; 2]> = BTreeMap::new();
    let mut ran = 0;
    for group in doc.get("testGroups").arr() {
        assert_eq!(group.get("encoding").str(), "asn");
        for t in group.get("tests").arr() {
            let id = t.get("tcId").num();
            let result = t.get("result").str();
            let key = match parse(&unhex(t.get("public").str())) {
                Ok(PublicKey::P256(k)) => Some(k),
                _ => None,
            };
            if let Some(k) = &key {
                let shared = secret(t.get("private").str()).agree(k);
                assert_eq!(
                    shared.as_bytes()[..],
                    unhex(t.get("shared").str())[..],
                    "#{id}"
                );
            }
            let flags: Vec<&str> = t.get("flags").arr().iter().map(Json::str).collect();
            match result {
                "valid" => assert!(key.is_some(), "#{id} {flags:?} refused"),
                "invalid" => assert!(key.is_none(), "#{id} {flags:?} accepted"),
                _ => assert!(
                    key.is_none() || !flags.contains(&"InvalidAsn"),
                    "#{id} BER accepted"
                ),
            }
            for f in flags {
                let slot = tally.entry((result.to_owned(), f.to_owned())).or_default();
                slot[usize::from(key.is_none())] += 1;
            }
            ran += 1;
        }
    }
    assert_eq!(ran, doc.get("numberOfTests").num() as usize);
    for ((result, flag), [accepted, refused]) in &tally {
        println!("{result:<10} {flag:<24} accepted {accepted:>3} refused {refused:>3}");
    }
    let row = |r: &str, f: &str| tally[&(r.to_owned(), f.to_owned())];
    assert_eq!(ran, 612);
    assert_eq!(row("acceptable", "InvalidAsn"), [0, 222]);
    assert_eq!(row("acceptable", "CompressedPublic"), [1, 0]);
}
