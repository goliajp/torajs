//! Project Wycheproof vectors for the NIST curves (tests/data, Apache-2.0):
//! ECDH and ECDSA verification in both signature encodings, on P-256 with
//! SHA-256 and on P-384 with SHA-384.
//!
//! The runners count the tests against `numberOfTests`, so a parser that
//! silently skips a group fails.

mod json;

use json::{Json, unhex};

fn load(name: &str) -> Json {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    Json::parse(&std::fs::read_to_string(&path).expect("read vector file"))
}

/// The private keys are minimal-length two's complement integers (one
/// byte longer with a leading zero, or shorter than `L`): left-pad or
/// strip to `L` bytes.
fn scalar<const L: usize>(hex: &str) -> [u8; L] {
    let v = unhex(hex);
    let mut out = [0u8; L];
    if v.len() > L {
        let (lead, rest) = v.split_at(v.len() - L);
        assert!(lead.iter().all(|&b| b == 0), "private key too long");
        out.copy_from_slice(rest);
    } else {
        out[L - v.len()..].copy_from_slice(&v);
    }
    out
}

/// The slot of a test result: valid, acceptable, invalid.
fn slot(t: &Json) -> usize {
    match t.get("result").str() {
        "valid" => 0,
        "acceptable" => 1,
        "invalid" => 2,
        other => panic!("#{}: unexpected result {other}", t.get("tcId").num()),
    }
}

/// The tests of a P-curve module `$m`: ECDH on `$ecdh` and ECDSA with
/// `$hash` on `$der` / `$p1363`, each checked against its valid,
/// acceptable and invalid counts.
macro_rules! curve_vectors {
    (
        $m:ident, $curve:literal, $sha:literal, $hash:path,
        $ecdh:literal => $ecdh_counts:expr,
        $der:literal => $der_counts:expr,
        $p1363:literal => $p1363_counts:expr $(,)?
    ) => {
        mod $m {
            use super::{load, scalar, slot, unhex};
            use torajs_crypto::$m::{
                ELEMENT_LEN, InvalidPublicKey, InvalidSignature, PublicKey, SecretKey, Signature,
            };

            #[test]
            fn ecdh_ecpoint_vectors() {
                let doc = load($ecdh);
                let mut counts = [0usize; 3];
                let mut ran = 0;
                for group in doc.get("testGroups").arr() {
                    assert_eq!(group.get("curve").str(), $curve, "curve");
                    assert_eq!(group.get("encoding").str(), "ecpoint", "encoding");
                    for t in group.get("tests").arr() {
                        let id = t.get("tcId").num();
                        let key = SecretKey::from_bytes(&scalar(t.get("private").str()))
                            .unwrap_or_else(|e| panic!("#{id}: private key: {e}"));
                        let public = PublicKey::from_sec1(&unhex(t.get("public").str()));
                        let shared = unhex(t.get("shared").str());
                        let slot = slot(t);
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
                assert_eq!(ran, doc.get("numberOfTests").num() as usize);
                assert_eq!(counts, $ecdh_counts);
            }

            /// Runs an ECDSA verification file; `parse` reads the `sig`
            /// field in the file's encoding. Returns the valid, acceptable
            /// and invalid counts.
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
                    assert_eq!(group.get("sha").str(), $sha, "{file}: sha");
                    let key = group.get("publicKey");
                    assert_eq!(key.get("curve").str(), $curve, "{file}: curve");
                    // wx / wy carry a sign byte; the SEC1 form is exact
                    let q = PublicKey::from_sec1(&unhex(key.get("uncompressed").str()))
                        .unwrap_or_else(|e| panic!("{file}: public key: {e}"));
                    for t in group.get("tests").arr() {
                        let id = t.get("tcId").num();
                        let digest = $hash(&unhex(t.get("msg").str()));
                        let verdict = parse(&unhex(t.get("sig").str()))
                            .and_then(|sig| q.verify(&digest, &sig));
                        let slot = slot(t);
                        // no file has acceptable cases; one appearing fails the counts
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
            fn ecdsa_der_vectors() {
                let counts = ecdsa_vectors($der, "EcdsaVerify", Signature::from_der);
                assert_eq!(counts, $der_counts);
            }

            #[test]
            fn ecdsa_p1363_vectors() {
                let counts = ecdsa_vectors($p1363, "EcdsaP1363Verify", |b| {
                    // a signature of any other length is invalid
                    let fixed: &[u8; 2 * ELEMENT_LEN] =
                        b.try_into().map_err(|_| InvalidSignature)?;
                    Signature::from_bytes(fixed)
                });
                assert_eq!(counts, $p1363_counts);
            }
        }
    };
}

curve_vectors!(
    p256, "secp256r1", "SHA-256", torajs_crypto::sha2::sha256,
    "ecdh_secp256r1_ecpoint_test.json" => [330, 1, 24],
    "ecdsa_secp256r1_sha256_test.json" => [174, 0, 310],
    "ecdsa_secp256r1_sha256_p1363_test.json" => [173, 0, 89],
);

curve_vectors!(
    p384, "secp384r1", "SHA-384", torajs_crypto::sha2::sha384,
    "ecdh_secp384r1_ecpoint_test.json" => [771, 1, 18],
    "ecdsa_secp384r1_sha384_test.json" => [194, 0, 310],
    "ecdsa_secp384r1_sha384_p1363_test.json" => [193, 0, 87],
);
