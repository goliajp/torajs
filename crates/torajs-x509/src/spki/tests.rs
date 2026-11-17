//! Project Wycheproof `ecdh_secp256r1_test.json` and
//! `ecdh_secp384r1_test.json` (tests/data, Apache-2.0): peer keys as DER
//! `SubjectPublicKeyInfo`. A key the parser accepts must give the expected
//! shared secret; `valid` keys must be accepted, `invalid` ones and every
//! BER-but-not-DER (`InvalidAsn`) one refused. A key on the other curve
//! counts as refused.

#[path = "../../tests/json/mod.rs"]
mod json;

use std::borrow::ToOwned;
use std::collections::BTreeMap;
use std::println;
use std::string::String;
use std::vec::Vec;

use json::{Json, unhex};
use torajs_crypto::{p256, p384};

use super::{PublicKey, parse};

/// The private key left-padded to the curve's scalar length; some vectors
/// carry a leading zero byte beyond it.
fn pad<const N: usize>(hex: &str) -> [u8; N] {
    let v = unhex(hex);
    let v = &v[v.iter().position(|&b| b != 0).unwrap_or(v.len())..];
    let mut d = [0u8; N];
    d[N - v.len()..].copy_from_slice(v);
    d
}

/// The shared secret, or `None` when the parser refuses the peer key or
/// decodes a key on a curve other than `curve`.
fn agree(curve: &str, private: &str, public: &[u8]) -> Option<Vec<u8>> {
    match (curve, parse(public)) {
        ("secp256r1", Ok(PublicKey::P256(k))) => {
            let d = p256::SecretKey::from_bytes(&pad(private)).expect("private key");
            Some(d.agree(&k).as_bytes().to_vec())
        }
        ("secp384r1", Ok(PublicKey::P384(k))) => {
            let d = p384::SecretKey::from_bytes(&pad(private)).expect("private key");
            Some(d.agree(&k).as_bytes().to_vec())
        }
        _ => None,
    }
}

/// Runs one file and returns the [accepted, refused] counts of its valid,
/// acceptable and invalid tests.
fn run(file: &str, curve: &str) -> [[usize; 2]; 3] {
    let path = std::format!("{}/tests/data/{file}", env!("CARGO_MANIFEST_DIR"));
    let doc = Json::parse(&std::fs::read_to_string(path).expect("read vector file"));
    let mut counts = [[0usize; 2]; 3];
    // (result, flag) -> [accepted, refused]
    let mut tally: BTreeMap<(String, String), [usize; 2]> = BTreeMap::new();
    let mut ran = 0;
    for group in doc.get("testGroups").arr() {
        assert_eq!(group.get("encoding").str(), "asn");
        assert_eq!(group.get("curve").str(), curve);
        for t in group.get("tests").arr() {
            let id = t.get("tcId").num();
            let result = t.get("result").str();
            let shared = agree(curve, t.get("private").str(), &unhex(t.get("public").str()));
            if let Some(s) = &shared {
                assert_eq!(s[..], unhex(t.get("shared").str())[..], "#{id}");
            }
            let refused = usize::from(shared.is_none());
            let flags: Vec<&str> = t.get("flags").arr().iter().map(Json::str).collect();
            let kind = match result {
                "valid" => {
                    assert!(shared.is_some(), "#{id} {flags:?} refused");
                    0
                }
                "acceptable" => {
                    assert!(
                        shared.is_none() || !flags.contains(&"InvalidAsn"),
                        "#{id} BER accepted"
                    );
                    1
                }
                "invalid" => {
                    assert!(shared.is_none(), "#{id} {flags:?} accepted");
                    2
                }
                other => panic!("#{id}: unexpected result {other}"),
            };
            counts[kind][refused] += 1;
            for f in flags {
                let slot = tally.entry((result.to_owned(), f.to_owned())).or_default();
                slot[refused] += 1;
            }
            ran += 1;
        }
    }
    assert_eq!(ran, doc.get("numberOfTests").num() as usize);
    for ((result, flag), [accepted, refused]) in &tally {
        println!("{result:<10} {flag:<24} accepted {accepted:>3} refused {refused:>3}");
    }
    println!("{file}: ran {ran}, [accepted, refused] by result {counts:?}");
    let row = |r: &str, f: &str| tally[&(r.to_owned(), f.to_owned())];
    assert_eq!(row("acceptable", "InvalidAsn"), [0, 222]);
    assert_eq!(row("acceptable", "CompressedPublic"), [1, 0]);
    counts
}

#[test]
fn wycheproof_ecdh_p256_spki() {
    let counts = run("ecdh_secp256r1_test.json", "secp256r1");
    assert_eq!(counts, [[330, 0], [1, 229], [0, 52]]);
}

#[test]
fn wycheproof_ecdh_p384_spki() {
    let counts = run("ecdh_secp384r1_test.json", "secp384r1");
    assert_eq!(counts, [[771, 0], [1, 229], [0, 46]]);
}
