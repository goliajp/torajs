//! Which algorithm identifiers and public keys `verify_signature` accepts,
//! and which error it gives for the rest. Keys and signatures come from
//! the Wycheproof files in `torajs-crypto`'s test data.

#[path = "../src/test_json.rs"]
mod json;

use json::{Json, unhex};
use torajs_x509::{Error, oid, verify_signature};

const NULL: &[u8] = &[0x05, 0x00];

/// Key, message and signature of the first valid test of a file.
fn sample(file: &str) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let path = format!(
        "{}/../torajs-crypto/tests/data/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let doc = Json::parse(&std::fs::read_to_string(&path).expect("read vector file"));
    assert!(doc.get("numberOfTests").num() > 0.0, "{file}");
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

fn ec() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    sample("ecdsa_secp256r1_sha256_test.json")
}

fn rsa() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    sample("rsa_signature_2048_sha256_test.json")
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

/// A `SubjectPublicKeyInfo` with the given algorithm and key bytes.
fn spki(alg: &[u8], key: &[u8]) -> Vec<u8> {
    let mut bits = vec![0];
    bits.extend_from_slice(key);
    let mut content = alg.to_vec();
    content.extend(tlv(0x03, &bits));
    tlv(0x30, &content)
}

/// Replaces the algorithm of a P-256 or RSA `SubjectPublicKeyInfo` taken
/// from the vectors, keeping its key bytes.
fn with_key_alg(original: &[u8], key_alg: &[u8]) -> Vec<u8> {
    let key = torajs_x509::der::Reader::read_all(original, |r| {
        r.read_sequence(|r| {
            r.read(torajs_x509::der::Tag::SEQUENCE)?;
            r.read_bit_string_bytes()
        })
    })
    .unwrap();
    spki(key_alg, key)
}

#[test]
fn ecdsa_identifier_takes_no_parameters() {
    let (key, msg, sig) = ec();
    let id = oid::ECDSA_WITH_SHA256;
    assert_eq!(verify_signature(&alg(id, None), &key, &msg, &sig), Ok(()));
    assert_eq!(
        verify_signature(&alg(id, Some(NULL)), &key, &msg, &sig),
        Err(Error::UnsupportedSignatureAlgorithm)
    );
}

#[test]
fn refused_signature_algorithms() {
    let (key, msg, sig) = rsa();
    let refused: [&[u8]; 5] = [
        &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x04], // md5WithRSAEncryption
        &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x05], // sha1WithRSAEncryption
        &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0e], // sha224WithRSAEncryption
        &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x01],             // ecdsa-with-SHA1
        &[0x2b, 0x65, 0x70],                                     // id-Ed25519
    ];
    for id in refused {
        for params in [None, Some(NULL)] {
            assert_eq!(
                verify_signature(&alg(id, params), &key, &msg, &sig),
                Err(Error::UnsupportedSignatureAlgorithm),
                "{id:02x?}"
            );
        }
    }
    let pkcs1 = oid::SHA256_WITH_RSA_ENCRYPTION;
    assert_eq!(
        verify_signature(&alg(pkcs1, Some(&[0x04, 0x00])), &key, &msg, &sig),
        Err(Error::UnsupportedSignatureAlgorithm)
    );
}

#[test]
fn algorithm_must_apply_to_the_key() {
    let (ec_key, ec_msg, ec_sig) = ec();
    let (rsa_key, rsa_msg, rsa_sig) = rsa();
    let mismatch = Err(Error::UnsupportedSignatureAlgorithmForPublicKey);
    let pkcs1 = alg(oid::SHA256_WITH_RSA_ENCRYPTION, Some(NULL));
    let ecdsa = alg(oid::ECDSA_WITH_SHA256, None);
    assert_eq!(
        verify_signature(&pkcs1, &ec_key, &ec_msg, &ec_sig),
        mismatch
    );
    assert_eq!(
        verify_signature(&ecdsa, &rsa_key, &rsa_msg, &rsa_sig),
        mismatch
    );
}

#[test]
fn malformed_input() {
    let (key, msg, sig) = ec();
    let mut id = alg(oid::ECDSA_WITH_SHA256, None);
    assert_eq!(
        verify_signature(&id, &key, &msg, &sig[1..]),
        Err(Error::InvalidSignatureForPublicKey)
    );
    let mut long_key = key.clone();
    long_key.push(0);
    assert_eq!(
        verify_signature(&id, &long_key, &msg, &sig),
        Err(Error::TrailingData)
    );
    id.push(0);
    assert_eq!(
        verify_signature(&id, &key, &msg, &sig),
        Err(Error::TrailingData)
    );
    assert_eq!(verify_signature(&[], &key, &msg, &sig), Err(Error::BadDer));
}

#[test]
fn refused_public_keys() {
    let (ec_key, msg, sig) = ec();
    let (rsa_key, ..) = rsa();
    let id = alg(oid::ECDSA_WITH_SHA256, None);
    let unsupported = Err(Error::UnsupportedPublicKey);
    let ec_alg = |curve: &[u8]| alg(oid::EC_PUBLIC_KEY, Some(&tlv(0x06, curve)));
    // the right point under another curve's name: P-521 is not accepted,
    // and the point is not on P-384
    let p521 = [0x2b, 0x81, 0x04, 0x00, 0x23];
    for key in [
        with_key_alg(&ec_key, &ec_alg(&p521)),
        with_key_alg(&ec_key, &ec_alg(oid::SECP384R1)),
        with_key_alg(&ec_key, &alg(oid::EC_PUBLIC_KEY, None)),
        with_key_alg(&ec_key, &alg(oid::EC_PUBLIC_KEY, Some(NULL))),
    ] {
        assert_eq!(verify_signature(&id, &key, &msg, &sig), unsupported);
    }
    // rsaEncryption needs NULL parameters; an id-RSASSA-PSS key is refused
    let pkcs1 = alg(oid::SHA256_WITH_RSA_ENCRYPTION, Some(NULL));
    for key_alg in [alg(oid::RSA_ENCRYPTION, None), alg(oid::RSASSA_PSS, None)] {
        let key = with_key_alg(&rsa_key, &key_alg);
        assert_eq!(verify_signature(&pkcs1, &key, &msg, &sig), unsupported);
    }
}

// a 1024-bit key and a SHA-256 PKCS #1 v1.5 signature, made with
//   openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:1024 -out k.pem
//   printf 'torajs-x509 rsa 1024' > msg
//   openssl pkey -in k.pem -pubout -outform DER -out spki.der
//   openssl dgst -sha256 -sign k.pem -out sig msg
const RSA_1024_SPKI: &str = "30819f300d06092a864886f70d010101050003818d00308189028181009f8e4170c5ae6db665da687a2fae4886401338d4e2daea1100105a8b59fbac31edda549a3351a3be15cafa84e0d8d4ffd5c49c882b74d207e6871307a6e17abef91f6ac2640d690249978b477a950c777b06400fa4933438e2ac022ea4274be31834b4cdb67c9a8ce2674c887f644cdc0b6d73f998ceadb92105263f40335bb10203010001";
const RSA_1024_MSG: &[u8] = b"torajs-x509 rsa 1024";
const RSA_1024_SIG: &str = "3b7eed3c4a5af5179e9d89e0cc5e436dd94cfc95f28372ba537910cbd585f527a52bccfbc06c72761673c1f49c2beeea10acea00ec1196e7d4139b04742e66e79016ea7f2cf29adbb9648b8034a8bcf9f9454b46e93937eb41cd77d27592d9747925a8f182e09fe8c5704381a7290bd19d0b413edc2088159fef673ec8c02a6b";

#[test]
fn rsa_modulus_range_is_torajs_crypto_s() {
    let pkcs1 = alg(oid::SHA256_WITH_RSA_ENCRYPTION, Some(NULL));
    let key = unhex(RSA_1024_SPKI);
    let sig = unhex(RSA_1024_SIG);
    // 1024 bits: the crate sets no floor of its own
    assert_eq!(verify_signature(&pkcs1, &key, RSA_1024_MSG, &sig), Ok(()));
    let mut forged = sig.clone();
    forged[0] ^= 1;
    assert_eq!(
        verify_signature(&pkcs1, &key, RSA_1024_MSG, &forged),
        Err(Error::InvalidSignatureForPublicKey)
    );
    // 1023 bits: below rsa::MIN_MODULUS_BITS
    let rsa_alg = alg(oid::RSA_ENCRYPTION, Some(NULL));
    let mut n = vec![0xff; 128];
    n[0] = 0x7f;
    let mut ints = tlv(0x02, &n);
    ints.extend_from_slice(&[0x02, 0x03, 0x01, 0x00, 0x01]);
    let short = spki(&rsa_alg, &tlv(0x30, &ints));
    assert_eq!(
        verify_signature(&pkcs1, &short, RSA_1024_MSG, &sig),
        Err(Error::UnsupportedPublicKey)
    );
}

#[test]
fn error_display() {
    let cases = [
        (
            Error::UnsupportedSignatureAlgorithm,
            "unsupported signature algorithm",
        ),
        (
            Error::UnsupportedPublicKey,
            "unsupported or invalid public key",
        ),
        (
            Error::UnsupportedSignatureAlgorithmForPublicKey,
            "signature algorithm does not apply to the public key",
        ),
        (
            Error::InvalidSignatureForPublicKey,
            "invalid signature for the public key",
        ),
    ];
    for (e, text) in cases {
        assert_eq!(e.to_string(), text);
    }
}
