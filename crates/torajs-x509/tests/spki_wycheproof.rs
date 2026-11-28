//! Project Wycheproof `ecdh_secp256r1_test.json` and
//! `ecdh_secp384r1_test.json` (tests/data, Apache-2.0): peer keys as DER
//! `SubjectPublicKeyInfo`, given to `verify_signature` with ECDSA and a
//! signature that cannot verify. A key the parser accepts gets
//! `InvalidSignatureForPublicKey`, a refused one any other error. `valid`
//! keys must be accepted, `invalid` ones and every BER-but-not-DER
//! (`InvalidAsn`) one refused. A key on the other curve counts as refused.

// the shared reader is also used by tests that read other fields
#[allow(dead_code)]
#[path = "../src/test_json.rs"]
mod json;

use std::collections::BTreeMap;

use json::{Json, unhex};
use torajs_x509::der::Reader;
use torajs_x509::{Error, oid, verify_signature};

/// `AlgorithmIdentifier { ecdsa-with-SHA256 }`.
const ECDSA_SHA256: &[u8] = &[
    0x30, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02,
];

/// `Ecdsa-Sig-Value { r 1, s 1 }`: well formed on both curves, never valid.
const BAD_SIG: &[u8] = &[0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01];

/// The `namedCurve` of an accepted EC key.
fn named_curve(spki: &[u8]) -> &[u8] {
    Reader::read_all(spki, |r| {
        r.read_sequence(|r| {
            let curve = r.read_sequence(|r| {
                assert_eq!(r.read_oid()?, oid::EC_PUBLIC_KEY);
                r.read_oid()
            })?;
            r.read_bit_string_bytes()?;
            Ok(curve)
        })
    })
    .expect("an accepted key is a DER SubjectPublicKeyInfo")
}

/// Whether the key is accepted as a key on `curve`.
fn accepted(curve: &[u8], spki: &[u8]) -> bool {
    match verify_signature(ECDSA_SHA256, spki, b"msg", BAD_SIG) {
        Err(Error::InvalidSignatureForPublicKey) => named_curve(spki) == curve,
        Ok(()) => panic!("a signature of r = s = 1 verified"),
        Err(_) => false,
    }
}

/// Runs one file and returns the [accepted, refused] counts of its valid,
/// acceptable and invalid tests.
fn run(file: &str, curve: &[u8]) -> [[usize; 2]; 3] {
    let path = format!("{}/tests/data/{file}", env!("CARGO_MANIFEST_DIR"));
    let doc = Json::parse(&std::fs::read_to_string(path).expect("read vector file"));
    let mut counts = [[0usize; 2]; 3];
    // (result, flag) -> [accepted, refused]
    let mut tally: BTreeMap<(String, String), [usize; 2]> = BTreeMap::new();
    let mut ran = 0;
    for group in doc.get("testGroups").arr() {
        assert_eq!(group.get("encoding").str(), "asn");
        for t in group.get("tests").arr() {
            let id = t.get("tcId").num();
            let result = t.get("result").str();
            let ok = accepted(curve, &unhex(t.get("public").str()));
            let refused = usize::from(!ok);
            let flags: Vec<&str> = t.get("flags").arr().iter().map(Json::str).collect();
            let kind = match result {
                "valid" => {
                    assert!(ok, "#{id} {flags:?} refused");
                    0
                }
                "acceptable" => {
                    assert!(!ok || !flags.contains(&"InvalidAsn"), "#{id} BER accepted");
                    1
                }
                "invalid" => {
                    assert!(!ok, "#{id} {flags:?} accepted");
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
    let counts = run("ecdh_secp256r1_test.json", oid::SECP256R1);
    assert_eq!(counts, [[330, 0], [1, 229], [0, 52]]);
}

#[test]
fn wycheproof_ecdh_p384_spki() {
    let counts = run("ecdh_secp384r1_test.json", oid::SECP384R1);
    assert_eq!(counts, [[771, 0], [1, 229], [0, 46]]);
}
