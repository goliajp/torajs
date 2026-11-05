//! Project Wycheproof vectors for X25519 (tests/data, Apache-2.0).
//!
//! The runner counts the tests against `numberOfTests`, so a parser that
//! silently skips a group fails.

mod json;

use json::{Json, unhex};
use torajs_crypto::x25519::{KEY_LEN, LowOrderPoint, PublicKey, SecretKey, x25519};

fn load(name: &str) -> Json {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    Json::parse(&std::fs::read_to_string(&path).expect("read vector file"))
}

fn key(t: &Json, field: &str) -> [u8; KEY_LEN] {
    unhex(t.get(field).str()).try_into().expect("32-byte field")
}

#[test]
fn x25519_vectors() {
    let file = "x25519_test.json";
    let doc = load(file);
    // valid, acceptable with a zero shared secret, other acceptable
    let mut counts = [0usize; 3];
    let mut ran = 0;
    for group in doc.get("testGroups").arr() {
        assert_eq!(group.get("curve").str(), "curve25519", "{file}: curve");
        for t in group.get("tests").arr() {
            let id = t.get("tcId").num();
            let private = key(t, "private");
            let public = key(t, "public");
            let shared = key(t, "shared");
            let zero = t
                .get("flags")
                .arr()
                .iter()
                .any(|f| f.str() == "ZeroSharedSecret");
            let got = x25519(&private, &public);
            let via_key = SecretKey::from_bytes(private)
                .agree(&PublicKey::from(public))
                .map(|s| *s.as_bytes());
            assert_eq!(got, via_key, "#{id}: x25519 and SecretKey::agree differ");
            match (t.get("result").str(), zero) {
                ("valid", false) => {
                    assert_eq!(got, Ok(shared), "#{id}");
                    counts[0] += 1;
                }
                ("acceptable", true) => {
                    assert_eq!(shared, [0; KEY_LEN], "#{id}: zero flag");
                    assert_eq!(got, Err(LowOrderPoint), "#{id}");
                    counts[1] += 1;
                }
                ("acceptable", false) => {
                    assert_eq!(got, Ok(shared), "#{id}");
                    counts[2] += 1;
                }
                (other, z) => panic!("#{id}: unexpected result {other} (zero shared {z})"),
            }
            ran += 1;
        }
    }
    assert_eq!(ran, doc.get("numberOfTests").num() as usize, "{file}");
    assert_eq!(counts, [264, 31, 223]);
}
