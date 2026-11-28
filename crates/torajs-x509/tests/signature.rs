//! `verify_signature` end to end over Project Wycheproof vectors
//! (Apache-2.0): every group's `publicKeyDer` is the `SubjectPublicKeyInfo`
//! and the `AlgorithmIdentifier` is built here from the group's hash, mask
//! hash and salt length. The ECDSA P-256 / SHA-256, P-384 / SHA-384, RSA
//! and most RSASSA-PSS files are read from `torajs-crypto`'s test data.
//! Each file's count is checked against `numberOfTests` and its split is
//! pinned, so a group skipped by mistake fails the run.

#[path = "../src/test_json.rs"]
mod json;

use json::{Json, unhex};
use torajs_x509::{Error, oid, verify_signature};

const NULL: &[u8] = &[0x05, 0x00];
const SHA1: &[u8] = &[0x2b, 0x0e, 0x03, 0x02, 0x1a];
const SHA224: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x04];

fn load(path: &str) -> Json {
    let path = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
    Json::parse(&std::fs::read_to_string(&path).expect("read vector file"))
}

fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let n = content.len();
    let mut out = vec![tag];
    match n {
        0..0x80 => out.push(n as u8),
        0x80..0x100 => out.extend([0x81, n as u8]),
        _ => out.extend([0x82, (n >> 8) as u8, n as u8]),
    }
    out.extend_from_slice(content);
    out
}

fn alg(id: &[u8], params: Option<&[u8]>) -> Vec<u8> {
    let mut content = tlv(0x06, id);
    content.extend_from_slice(params.unwrap_or_default());
    tlv(0x30, &content)
}

fn int(v: u64) -> Vec<u8> {
    let bytes = v.to_be_bytes();
    let start = bytes.iter().position(|&b| b != 0).unwrap_or(7);
    let mut content = if bytes[start] & 0x80 != 0 {
        vec![0]
    } else {
        vec![]
    };
    content.extend_from_slice(&bytes[start..]);
    tlv(0x02, &content)
}

/// `id-RSASSA-PSS` with every field present except, when `trailer` is
/// `None`, the trailer field; `hash_params` goes into both hash identifiers.
fn pss(
    hash: &[u8],
    mgf_hash: &[u8],
    salt: u64,
    trailer: Option<u64>,
    hash_params: Option<&[u8]>,
) -> Vec<u8> {
    let mut params = tlv(0xa0, &alg(hash, hash_params));
    params.extend(tlv(
        0xa1,
        &alg(oid::MGF1, Some(&alg(mgf_hash, hash_params))),
    ));
    params.extend(tlv(0xa2, &int(salt)));
    if let Some(t) = trailer {
        params.extend(tlv(0xa3, &int(t)));
    }
    alg(oid::RSASSA_PSS, Some(&tlv(0x30, &params)))
}

fn hash_oid(name: &str) -> &'static [u8] {
    match name {
        "SHA-1" => SHA1,
        "SHA-224" => SHA224,
        "SHA-256" => oid::SHA256,
        "SHA-384" => oid::SHA384,
        "SHA-512" => oid::SHA512,
        other => panic!("unexpected hash {other}"),
    }
}

/// Runs every test of a file through `verify_signature` with the identifier
/// `alg_of(group)` gives; when it also says the group is outside the
/// accepted set, every test must fail with `UnsupportedSignatureAlgorithm`.
/// Returns the valid, acceptable, invalid and unsupported counts.
fn run(path: &str, alg_of: impl Fn(&Json) -> (Vec<u8>, bool)) -> [usize; 4] {
    let doc = load(path);
    let mut counts = [0usize; 4];
    for group in doc.get("testGroups").arr() {
        let spki = unhex(group.get("publicKeyDer").str());
        let (alg, supported) = alg_of(group);
        for t in group.get("tests").arr() {
            let id = t.get("tcId").num();
            let verdict = verify_signature(
                &alg,
                &spki,
                &unhex(t.get("msg").str()),
                &unhex(t.get("sig").str()),
            );
            let (slot, want) = match (supported, t.get("result").str()) {
                (false, _) => (3, Err(Error::UnsupportedSignatureAlgorithm)),
                (true, "valid") => (0, Ok(())),
                // RSA: a DigestInfo without the NULL parameters, refused
                (true, "acceptable") => (1, Err(Error::InvalidSignatureForPublicKey)),
                (true, _) => (2, Err(Error::InvalidSignatureForPublicKey)),
            };
            assert_eq!(verdict, want, "{path} #{id}");
            counts[slot] += 1;
        }
    }
    let total = doc.get("numberOfTests").num() as usize;
    assert_eq!(counts.iter().sum::<usize>(), total, "{path}");
    println!(
        "{path}: valid {} acceptable {} invalid {} unsupported {}",
        counts[0], counts[1], counts[2], counts[3]
    );
    counts
}

const CRYPTO: &str = "../torajs-crypto/tests/data";

fn ecdsa(file: &str) -> [usize; 4] {
    run(file, |g| {
        let id = match g.get("sha").str() {
            "SHA-256" => oid::ECDSA_WITH_SHA256,
            "SHA-384" => oid::ECDSA_WITH_SHA384,
            "SHA-512" => oid::ECDSA_WITH_SHA512,
            other => panic!("unexpected hash {other}"),
        };
        (alg(id, None), true)
    })
}

#[test]
fn ecdsa_vectors() {
    let cases = [
        (
            format!("{CRYPTO}/ecdsa_secp256r1_sha256_test.json"),
            [174, 0, 310, 0],
        ),
        (
            "tests/data/ecdsa_secp256r1_sha512_test.json".into(),
            [243, 0, 311, 0],
        ),
        (
            "tests/data/ecdsa_secp384r1_sha256_test.json".into(),
            [162, 0, 310, 0],
        ),
        (
            format!("{CRYPTO}/ecdsa_secp384r1_sha384_test.json"),
            [194, 0, 310, 0],
        ),
        (
            "tests/data/ecdsa_secp384r1_sha512_test.json".into(),
            [231, 0, 311, 0],
        ),
    ];
    for (file, want) in cases {
        assert_eq!(ecdsa(&file), want, "{file}");
    }
}

#[test]
fn rsa_pkcs1_vectors() {
    let cases = [
        (2048, "sha256", [9, 1, 249]),
        (2048, "sha384", [7, 1, 250]),
        (2048, "sha512", [8, 1, 250]),
        (3072, "sha256", [8, 1, 250]),
        (3072, "sha384", [7, 1, 251]),
        (3072, "sha512", [8, 1, 251]),
        (4096, "sha256", [7, 1, 250]),
        (4096, "sha384", [7, 1, 251]),
        (4096, "sha512", [7, 1, 251]),
    ];
    for (bits, sha, [valid, acceptable, invalid]) in cases {
        let file = format!("{CRYPTO}/rsa_signature_{bits}_{sha}_test.json");
        // RFC 4055 §5: NULL parameters, and absent ones accepted too
        for params in [Some(NULL), None] {
            let counts = run(&file, |g| {
                let id = match g.get("sha").str() {
                    "SHA-256" => oid::SHA256_WITH_RSA_ENCRYPTION,
                    "SHA-384" => oid::SHA384_WITH_RSA_ENCRYPTION,
                    "SHA-512" => oid::SHA512_WITH_RSA_ENCRYPTION,
                    other => panic!("unexpected hash {other}"),
                };
                (alg(id, params), true)
            });
            assert_eq!(counts, [valid, acceptable, invalid, 0], "{file}");
        }
    }
}

fn pss_group(g: &Json) -> (Vec<u8>, bool) {
    assert_eq!(g.get("mgf").str(), "MGF1");
    let (sha, mgf_sha) = (g.get("sha").str(), g.get("mgfSha").str());
    let salt = g.get("sLen").num() as u64;
    let hash_len = match sha {
        "SHA-256" => Some(32),
        "SHA-384" => Some(48),
        "SHA-512" => Some(64),
        _ => None,
    };
    let supported = hash_len == Some(salt) && mgf_sha == sha;
    (
        pss(hash_oid(sha), hash_oid(mgf_sha), salt, None, None),
        supported,
    )
}

#[test]
fn rsa_pss_vectors() {
    let cases = [
        (
            format!("{CRYPTO}/rsa_pss_2048_sha256_mgf1_0_test.json"),
            [0, 0, 0, 103],
        ),
        (
            format!("{CRYPTO}/rsa_pss_2048_sha256_mgf1_32_test.json"),
            [63, 0, 45, 0],
        ),
        (
            format!("{CRYPTO}/rsa_pss_2048_sha384_mgf1_48_test.json"),
            [95, 0, 46, 0],
        ),
        (
            format!("{CRYPTO}/rsa_pss_3072_sha256_mgf1_32_test.json"),
            [63, 0, 45, 0],
        ),
        (
            format!("{CRYPTO}/rsa_pss_4096_sha256_mgf1_32_test.json"),
            [63, 0, 45, 0],
        ),
        (
            format!("{CRYPTO}/rsa_pss_4096_sha384_mgf1_48_test.json"),
            [95, 0, 46, 0],
        ),
        (
            format!("{CRYPTO}/rsa_pss_4096_sha512_mgf1_32_test.json"),
            [0, 0, 0, 177],
        ),
        (
            format!("{CRYPTO}/rsa_pss_4096_sha512_mgf1_64_test.json"),
            [132, 0, 47, 0],
        ),
        ("tests/data/rsa_pss_misc_test.json".into(), [3, 0, 0, 147]),
    ];
    for (file, want) in cases {
        assert_eq!(run(&file, pss_group), want, "{file}");
    }
}

/// The first valid test of the SHA-256 / salt 32 PSS file: key, message and
/// signature.
fn pss_sample() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let doc = load(&format!("{CRYPTO}/rsa_pss_2048_sha256_mgf1_32_test.json"));
    let group = &doc.get("testGroups").arr()[0];
    let t = group
        .get("tests")
        .arr()
        .iter()
        .find(|t| t.get("result").str() == "valid")
        .expect("a valid test");
    let hex = |j: &Json, k: &str| unhex(j.get(k).str());
    (hex(group, "publicKeyDer"), hex(t, "msg"), hex(t, "sig"))
}

#[test]
fn pss_parameter_forms() {
    let (spki, msg, sig) = pss_sample();
    let s256 = oid::SHA256;
    let check = |alg: Vec<u8>| verify_signature(&alg, &spki, &msg, &sig);
    assert_eq!(check(pss(s256, s256, 32, None, None)), Ok(()));
    // RFC 4055 §2.1: hash identifiers with NULL parameters
    assert_eq!(check(pss(s256, s256, 32, None, Some(NULL))), Ok(()));
    // RFC 4055 §3.1: an explicit trailer field of 1
    assert_eq!(check(pss(s256, s256, 32, Some(1), None)), Ok(()));
    let unsupported = Err(Error::UnsupportedSignatureAlgorithm);
    assert_eq!(check(pss(s256, s256, 32, Some(2), None)), unsupported);
    assert_eq!(check(pss(s256, oid::SHA384, 32, None, None)), unsupported);
    assert_eq!(check(pss(s256, s256, 20, None, None)), unsupported);
    assert_eq!(
        check(pss(s256, s256, 32, None, Some(&[0x04, 0x00]))),
        unsupported
    );
    assert_eq!(check(alg(oid::RSASSA_PSS, None)), unsupported);
    // saltLength left at its default of 20
    let mut params = tlv(0xa0, &alg(s256, None));
    params.extend(tlv(0xa1, &alg(oid::MGF1, Some(&alg(s256, None)))));
    assert_eq!(
        check(alg(oid::RSASSA_PSS, Some(&tlv(0x30, &params)))),
        unsupported
    );
    // the same signature under PKCS #1 v1.5 does not verify
    let pkcs1 = alg(oid::SHA256_WITH_RSA_ENCRYPTION, Some(NULL));
    assert_eq!(check(pkcs1), Err(Error::InvalidSignatureForPublicKey));
}
