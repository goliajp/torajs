//! Project Wycheproof `ecdh_secp256r1_test.json` and
//! `ecdh_secp384r1_test.json` (tests/data, Apache-2.0): peer keys as DER
//! `SubjectPublicKeyInfo`. A key the parser accepts must give the expected
//! shared secret; `valid` keys must be accepted, `invalid` ones and every
//! BER-but-not-DER (`InvalidAsn`) one refused. A key on the other curve
//! counts as refused.
//!
//! The files are read at run time. The published package leaves out
//! `tests/`, so there the two file tests skip; with `tests/data` present a
//! missing or unreadable file fails. A few keys are inlined so the shared
//! secret is checked in either case.

use std::borrow::ToOwned;
use std::collections::BTreeMap;
use std::println;
use std::string::String;
use std::vec::Vec;

use torajs_crypto::{p256, p384};

use super::{PublicKey, parse};
use crate::Error;
use crate::test_json::{Json, unhex};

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

/// The text of a vector file, or `None` when the whole `tests/data`
/// directory is absent.
fn read_vectors(file: &str) -> Option<String> {
    let dir = std::format!("{}/tests/data", env!("CARGO_MANIFEST_DIR"));
    if !std::path::Path::new(&dir).exists() {
        println!("skipped {file}: {dir} is not there (unpacked package)");
        return None;
    }
    let path = std::format!("{dir}/{file}");
    Some(std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}")))
}

/// One file's [accepted, refused] counts of its valid, acceptable and
/// invalid tests, and how many shared secrets it compared.
struct Outcome {
    counts: [[usize; 2]; 3],
    compared: usize,
}

/// The index of `result` among valid, acceptable and invalid, after
/// checking that the parser's verdict is allowed for it.
fn classify(id: f64, result: &str, flags: &[&str], accepted: bool) -> usize {
    match result {
        "valid" => {
            assert!(accepted, "#{id} {flags:?} refused");
            0
        }
        "acceptable" => {
            assert!(
                !accepted || !flags.contains(&"InvalidAsn"),
                "#{id} BER accepted"
            );
            1
        }
        "invalid" => {
            assert!(!accepted, "#{id} {flags:?} accepted");
            2
        }
        other => panic!("#{id}: unexpected result {other}"),
    }
}

/// Runs one file, or returns `None` when its directory is absent.
fn run(file: &str, curve: &str) -> Option<Outcome> {
    let doc = Json::parse(&read_vectors(file)?);
    let mut counts = [[0usize; 2]; 3];
    // (result, flag) -> [accepted, refused]
    let mut tally: BTreeMap<(String, String), [usize; 2]> = BTreeMap::new();
    let mut ran = 0;
    let mut compared = 0;
    for group in doc.get("testGroups").arr() {
        assert_eq!(group.get("encoding").str(), "asn");
        assert_eq!(group.get("curve").str(), curve);
        for t in group.get("tests").arr() {
            let id = t.get("tcId").num();
            let result = t.get("result").str();
            let shared = agree(curve, t.get("private").str(), &unhex(t.get("public").str()));
            if let Some(s) = &shared {
                assert_eq!(s[..], unhex(t.get("shared").str())[..], "#{id}");
                compared += 1;
            }
            let refused = usize::from(shared.is_none());
            let flags: Vec<&str> = t.get("flags").arr().iter().map(Json::str).collect();
            counts[classify(id, result, &flags, shared.is_some())][refused] += 1;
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
    println!(
        "{file}: ran {ran}, compared {compared} shared secrets, [accepted, refused] by result {counts:?}"
    );
    let row = |r: &str, f: &str| tally[&(r.to_owned(), f.to_owned())];
    assert_eq!(row("acceptable", "InvalidAsn"), [0, 222]);
    assert_eq!(row("acceptable", "CompressedPublic"), [1, 0]);
    Some(Outcome { counts, compared })
}

#[test]
fn wycheproof_ecdh_p256_spki() {
    let Some(o) = run("ecdh_secp256r1_test.json", "secp256r1") else {
        return;
    };
    assert_eq!(o.counts, [[330, 0], [1, 229], [0, 52]]);
    assert_eq!(o.compared, 331);
}

#[test]
fn wycheproof_ecdh_p384_spki() {
    let Some(o) = run("ecdh_secp384r1_test.json", "secp384r1") else {
        return;
    };
    assert_eq!(o.counts, [[771, 0], [1, 229], [0, 46]]);
    assert_eq!(o.compared, 772);
}

const P256_PRIVATE: &str = "0612465c89a023ab17855b0a6bcebfd3febb53aef84138647b5352e02c10c346";
const P256_SHARED: &str = "53020d908b0219328b658b525f26780e3ae12bcd952bb25a93bc0895e1714285";
// tcId 1, uncompressed
const P256_PUBLIC: &str = "3059301306072a8648ce3d020106082a8648ce3d0301070342000462d5bd3372af75fe85a040715d0f502428e07046868b0bfdfa61d731afe44f26ac333a93a9e70a81cd5a95b5bf8d13990eb741c8c38872b4a07d275a014e30cf";
// tcId 2, compressed
const P256_PUBLIC_COMPRESSED: &str = "3039301306072a8648ce3d020106082a8648ce3d0301070322000362d5bd3372af75fe85a040715d0f502428e07046868b0bfdfa61d731afe44f26";

const P384_PRIVATE: &str = "766e61425b2da9f846c09fc3564b93a6f8603b7392c785165bf20da948c49fd1fb1dee4edd64356b9f21c588b75dfd81";
const P384_SHARED: &str = "6461defb95d996b24296f5a1832b34db05ed031114fbe7d98d098f93859866e4de1e229da71fef0c77fe49b249190135";
// tcId 1, uncompressed
const P384_PUBLIC: &str = "3076301006072a8648ce3d020106052b8104002203620004790a6e059ef9a5940163183d4a7809135d29791643fc43a2f17ee8bf677ab84f791b64a6be15969ffa012dd9185d8796d9b954baa8a75e82df711b3b56eadff6b0f668c3b26b4b1aeb308a1fcc1c680d329a6705025f1c98a0b5e5bfcb163caa";
// tcId 2, compressed
const P384_PUBLIC_COMPRESSED: &str = "3046301006072a8648ce3d020106052b8104002203320002790a6e059ef9a5940163183d4a7809135d29791643fc43a2f17ee8bf677ab84f791b64a6be15969ffa012dd9185d8796";

#[test]
fn p256_keys_give_the_shared_secret() {
    let d = p256::SecretKey::from_bytes(&pad(P256_PRIVATE)).unwrap();
    for public in [P256_PUBLIC, P256_PUBLIC_COMPRESSED] {
        let der = unhex(public);
        let Ok(PublicKey::P256(k)) = parse(&der) else {
            panic!("not a P-256 key: {public}")
        };
        assert_eq!(d.agree(&k).as_bytes()[..], unhex(P256_SHARED)[..]);
    }
}

#[test]
fn p384_keys_give_the_shared_secret() {
    let d = p384::SecretKey::from_bytes(&pad(P384_PRIVATE)).unwrap();
    for public in [P384_PUBLIC, P384_PUBLIC_COMPRESSED] {
        let der = unhex(public);
        let Ok(PublicKey::P384(k)) = parse(&der) else {
            panic!("not a P-384 key: {public}")
        };
        assert_eq!(d.agree(&k).as_bytes()[..], unhex(P384_SHARED)[..]);
    }
}

#[test]
fn a_ber_length_is_refused() {
    // tcId 1 with the outer length in the long form
    let mut der = unhex(P256_PUBLIC);
    der.splice(1..2, [0x81, 0x59]);
    assert_eq!(parse(&der).err(), Some(Error::BadDer));
}
