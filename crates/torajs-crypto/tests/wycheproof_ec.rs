//! Project Wycheproof vectors for the NIST curves (tests/data, Apache-2.0):
//! P-256 ECDH, and P-256 ECDSA verification with SHA-256 in both
//! signature encodings.
//!
//! The runners count the tests against `numberOfTests`, so a parser that
//! silently skips a group fails.

mod json;

use json::{Json, unhex};
use torajs_crypto::p256::{
    ELEMENT_LEN, InvalidPublicKey, InvalidSignature, PublicKey, SecretKey, Signature,
};
use torajs_crypto::sha2::sha256;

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

/// Runs an ECDSA verification file; `parse` reads the `sig` field in the
/// file's encoding. Returns the valid, acceptable and invalid counts.
fn ecdsa_vectors(
    file: &str,
    kind: &str,
    parse: fn(&[u8]) -> Result<Signature, InvalidSignature>,
) -> [usize; 3] {
    let doc = load(file);
    let mut counts = [0usize; 3];
    let mut ran = 0;
    for group in doc.get("testGroups").arr() {
        assert_eq!(group.get("type").str(), kind, "{file}: type");
        assert_eq!(group.get("sha").str(), "SHA-256", "{file}: sha");
        let key = group.get("publicKey");
        assert_eq!(key.get("curve").str(), "secp256r1", "{file}: curve");
        // wx / wy carry a sign byte; the SEC1 form is exact
        let q = PublicKey::from_sec1(&unhex(key.get("uncompressed").str()))
            .unwrap_or_else(|e| panic!("{file}: public key: {e}"));
        for t in group.get("tests").arr() {
            let id = t.get("tcId").num();
            let digest = sha256(&unhex(t.get("msg").str()));
            let verdict = parse(&unhex(t.get("sig").str())).and_then(|sig| q.verify(&digest, &sig));
            let slot = match t.get("result").str() {
                "valid" => 0,
                "acceptable" => 1,
                "invalid" => 2,
                other => panic!("#{id}: unexpected result {other}"),
            };
            // neither file has acceptable cases; one appearing fails the counts
            if slot == 0 {
                assert_eq!(verdict, Ok(()), "{file} #{id}");
            } else {
                assert_eq!(verdict, Err(InvalidSignature), "{file} #{id}");
            }
            counts[slot] += 1;
            ran += 1;
        }
    }
    assert_eq!(ran, doc.get("numberOfTests").num() as usize, "{file}");
    counts
}

#[test]
fn ecdsa_p256_sha256_der_vectors() {
    let counts = ecdsa_vectors(
        "ecdsa_secp256r1_sha256_test.json",
        "EcdsaVerify",
        Signature::from_der,
    );
    assert_eq!(counts, [174, 0, 310]);
}

#[test]
fn ecdsa_p256_sha256_p1363_vectors() {
    let counts = ecdsa_vectors(
        "ecdsa_secp256r1_sha256_p1363_test.json",
        "EcdsaP1363Verify",
        |b| {
            // a signature of any other length is invalid
            let fixed: &[u8; 2 * ELEMENT_LEN] = b.try_into().map_err(|_| InvalidSignature)?;
            Signature::from_bytes(fixed)
        },
    );
    assert_eq!(counts, [173, 0, 89]);
}
