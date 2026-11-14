//! Signing against `tests/data/rsa_sign_test.txt`: keys of 1024 to 4096
//! bits made by the OpenSSL command line tool with its signatures of "abc"
//! (PKCS#1 v1.5, PSS with an empty salt, PSS with a hash-length salt), and
//! keys made with Python's integers (primes of different limb counts, the
//! OpenSSL 2048-bit key with `p` and `q` exchanged) with PKCS#1 v1.5
//! signatures computed by `pow`. Two of the Python keys, of 1041 and 4095
//! bits, also carry OpenSSL's hash-length-salt PSS signatures, made from
//! the components converted to an OpenSSL key. PKCS#1 v1.5 and empty-salt
//! PSS are deterministic and compared byte for byte; `pssfixed` lines are
//! this code's PSS signatures with a salt of `0x5a` bytes, each checked by
//! `openssl pkeyutl -verify` or `openssl dgst -verify` when it was
//! recorded.

use super::*;
use crate::sha2::{Sha256, Sha384, Sha512, sha256, sha384, sha512};
use crate::testutil::{BrokenRng, TestRng, hex, unhex};
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;

const DATA: &str = include_str!("../../tests/data/rsa_sign_test.txt");

/// The keys whose PSS encoding takes the two less common paths: 1041 bits,
/// where `modBits - 1` is a multiple of 8 and `emLen = k - 1`, and 4095
/// bits, where the top two bits of the encoded message are masked.
const PSS_EDGE_KEYS: [&str; 2] = ["uneven1041", "odd4095"];

struct TestKey {
    name: String,
    parts: [Vec<u8>; 7],
    sigs: Vec<(String, String, Vec<u8>)>,
}

impl TestKey {
    fn key(&self) -> PrivateKey {
        let [n, e, p, q, dp, dq, qinv] = &self.parts;
        PrivateKey::new(n, e, p, q, dp, dq, qinv).unwrap()
    }
}

fn keys() -> Vec<TestKey> {
    let mut keys: Vec<TestKey> = Vec::new();
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for line in DATA.lines() {
        let mut f = line.split(' ');
        match f.next().unwrap() {
            "key" => {
                parts.clear();
                keys.push(TestKey {
                    name: f.next().unwrap().into(),
                    parts: Default::default(),
                    sigs: Vec::new(),
                });
            }
            "sig" => {
                let (h, scheme, sig) = (f.next().unwrap(), f.next().unwrap(), f.next().unwrap());
                let k = keys.last_mut().unwrap();
                k.sigs.push((h.into(), scheme.into(), unhex(sig)));
            }
            _ => {
                parts.push(unhex(f.next().unwrap()));
                if parts.len() == 7 {
                    keys.last_mut().unwrap().parts = parts.clone().try_into().unwrap();
                }
            }
        }
    }
    assert_eq!(keys.len(), 8);
    keys
}

/// Signs "abc" with `scheme` and the hash named `h`; `pssfixed` uses the
/// fixed salt.
fn sign(key: &PrivateKey, h: &str, scheme: &str, rng: &mut TestRng) -> Result<Vec<u8>, SignError> {
    let mut sig = vec![0u8; key.modulus_len()];
    let len = match (h, scheme) {
        ("sha256", "pkcs1") => key.sign_pkcs1v15::<Sha256>(&sha256(b"abc"), rng, &mut sig),
        ("sha384", "pkcs1") => key.sign_pkcs1v15::<Sha384>(&sha384(b"abc"), rng, &mut sig),
        ("sha512", "pkcs1") => key.sign_pkcs1v15::<Sha512>(&sha512(b"abc"), rng, &mut sig),
        ("sha256", "pss0") => key.sign_pss::<Sha256>(&sha256(b"abc"), 0, rng, &mut sig),
        ("sha384", "pss0") => key.sign_pss::<Sha384>(&sha384(b"abc"), 0, rng, &mut sig),
        ("sha512", "pss0") => key.sign_pss::<Sha512>(&sha512(b"abc"), 0, rng, &mut sig),
        ("sha256", "pssfixed") => {
            key.sign_pss_with_salt::<Sha256>(&sha256(b"abc"), &[0x5a; 32], rng, &mut sig)
        }
        ("sha384", "pssfixed") => {
            key.sign_pss_with_salt::<Sha384>(&sha384(b"abc"), &[0x5a; 48], rng, &mut sig)
        }
        ("sha512", "pssfixed") => {
            key.sign_pss_with_salt::<Sha512>(&sha512(b"abc"), &[0x5a; 64], rng, &mut sig)
        }
        _ => unreachable!("{h} {scheme}"),
    }?;
    assert_eq!(len, key.modulus_len());
    Ok(sig)
}

fn verify_pss_h(key: &PublicKey, h: &str, sig: &[u8]) -> Result<(), InvalidSignature> {
    match h {
        "sha256" => key.verify_pss::<Sha256>(&sha256(b"abc"), 32, sig),
        "sha384" => key.verify_pss::<Sha384>(&sha384(b"abc"), 48, sig),
        _ => key.verify_pss::<Sha512>(&sha512(b"abc"), 64, sig),
    }
}

#[test]
fn deterministic_signatures_match_the_recorded_ones() {
    let mut rng = TestRng(0x9e3779b97f4a7c15);
    let mut checked = 0;
    for k in keys() {
        let key = k.key();
        for (h, scheme, want) in &k.sigs {
            if scheme == "pssh" {
                continue;
            }
            let got = sign(&key, h, scheme, &mut rng).unwrap();
            assert_eq!(hex(&got), hex(want), "{} {h} {scheme}", k.name);
            checked += 1;
        }
    }
    assert_eq!(checked, 53);
}

#[test]
fn hash_length_salts_interoperate_with_openssl() {
    let mut rng = TestRng(0x3c6ef372fe94f82b);
    let mut checked = 0;
    for k in keys() {
        let key = k.key();
        for (h, scheme, openssl_sig) in &k.sigs {
            if scheme != "pssh" {
                continue;
            }
            // OpenSSL's signature verifies here, and ours with a fresh salt
            verify_pss_h(key.public_key(), h, openssl_sig).unwrap();
            let mut sig = vec![0u8; key.modulus_len()];
            let len = match h.as_str() {
                "sha256" => key.sign_pss::<Sha256>(&sha256(b"abc"), 32, &mut rng, &mut sig),
                "sha384" => key.sign_pss::<Sha384>(&sha384(b"abc"), 48, &mut rng, &mut sig),
                _ => key.sign_pss::<Sha512>(&sha512(b"abc"), 64, &mut rng, &mut sig),
            };
            assert_eq!(len, Ok(key.modulus_len()));
            verify_pss_h(key.public_key(), h, &sig).unwrap();
            assert_ne!(&sig, openssl_sig, "a random salt gives a new signature");
            checked += 1;
        }
    }
    assert_eq!(checked, 17);
}

#[test]
fn blinding_does_not_change_the_signature() {
    let k = &keys()[1];
    let key = k.key();
    let a = sign(&key, "sha256", "pkcs1", &mut TestRng(1)).unwrap();
    let b = sign(&key, "sha256", "pkcs1", &mut TestRng(0xdeadbeef)).unwrap();
    assert_eq!(a, b);
    // the whole output buffer beyond k is left alone
    let mut big = vec![0xeeu8; key.modulus_len() + 3];
    let len = key.sign_pkcs1v15::<Sha256>(&sha256(b"abc"), &mut TestRng(2), &mut big);
    assert_eq!(len, Ok(key.modulus_len()));
    assert_eq!(big[..key.modulus_len()], a[..]);
    assert_eq!(big[key.modulus_len()..], [0xee; 3]);
}

#[test]
fn errors_are_reported_and_nothing_is_written() {
    let keys = keys();
    let key1024 = keys[0].key();
    let k = key1024.modulus_len();
    let mut rng = TestRng(7);
    let mut sig = vec![0u8; k];
    let d = sha512(b"abc");
    // 1024 bits: emLen 128 < 64 + 64 + 2, while a 62-byte salt fits
    assert_eq!(
        key1024.sign_pss::<Sha512>(&d, 64, &mut rng, &mut sig),
        Err(SignError::SaltTooLong)
    );
    assert_eq!(
        key1024.sign_pss::<Sha512>(&d, 62, &mut rng, &mut sig),
        Ok(k)
    );
    key1024
        .public_key()
        .verify_pss::<Sha512>(&d, 62, &sig)
        .unwrap();
    assert_eq!(
        key1024.sign_pss::<Sha512>(&d, usize::MAX, &mut rng, &mut sig),
        Err(SignError::SaltTooLong)
    );
    let mut short = vec![0u8; k - 1];
    assert_eq!(
        key1024.sign_pkcs1v15::<Sha512>(&d, &mut rng, &mut short),
        Err(SignError::BufferTooSmall)
    );
    assert_eq!(
        key1024.sign_pss::<Sha512>(&d, 0, &mut rng, &mut short),
        Err(SignError::BufferTooSmall)
    );
    let mut untouched = vec![0x11u8; k];
    assert_eq!(
        key1024.sign_pkcs1v15::<Sha512>(&d, &mut BrokenRng, &mut untouched),
        Err(SignError::Entropy)
    );
    assert_eq!(
        key1024.sign_pss::<Sha512>(&d, 0, &mut BrokenRng, &mut untouched),
        Err(SignError::Entropy)
    );
    assert_eq!(untouched, vec![0x11u8; k]);
}

#[test]
fn a_fault_in_the_crt_computation_is_caught() {
    for k in keys() {
        // a key that passed its checks and is corrupted afterwards, as a
        // memory or computation fault would: add one to dP or to qInv
        for which in [false, true] {
            let mut key = k.key();
            key.corrupt(which);
            let mut sig = vec![0x22u8; key.modulus_len()];
            let got = key.sign_pkcs1v15::<Sha256>(&sha256(b"abc"), &mut TestRng(3), &mut sig);
            assert_eq!(got, Err(SignError::Fault), "{} {which}", k.name);
            assert_eq!(sig, vec![0x22u8; key.modulus_len()]);
        }
    }
}

/// `x + delta` as big-endian bytes of the same length (no carry out).
fn bump(x: &[u8], delta: i16) -> Vec<u8> {
    let mut v = x.to_vec();
    let mut carry = delta;
    for b in v.iter_mut().rev() {
        let t = i16::from(*b) + carry;
        *b = t.rem_euclid(256) as u8;
        carry = t.div_euclid(256);
        if carry == 0 {
            break;
        }
    }
    v
}

#[test]
fn inconsistent_components_are_refused() {
    let keys = keys();
    let k = &keys[1];
    let [n, e, p, q, dp, dq, qinv] = &k.parts;
    let ok = |parts: [&[u8]; 7]| {
        let [n, e, p, q, dp, dq, qinv] = parts;
        PrivateKey::new(n, e, p, q, dp, dq, qinv).map(|_| ())
    };
    assert_eq!(ok([n, e, p, q, dp, dq, qinv]), Ok(()));
    // leading zeros are ignored
    let padded = [&[0, 0][..], n].concat();
    assert_eq!(ok([&padded, e, p, q, dp, dq, qinv]), Ok(()));
    let p2 = bump(p, 2);
    let p1 = bump(p, 1);
    let dp_wrong = bump(dp, 2);
    let dq_wrong = bump(dq, -2);
    let qinv_wrong = bump(qinv, 1);
    let e_wrong = [1, 0, 3];
    let mut bad: Vec<(&str, [&[u8]; 7])> = vec![
        ("p + 2", [n, e, &p2, q, dp, dq, qinv]),
        ("even p", [n, e, &p1, q, dp, dq, qinv]),
        ("p and q swapped, qInv kept", [n, e, q, p, dq, dp, qinv]),
        ("wrong dP", [n, e, p, q, &dp_wrong, dq, qinv]),
        ("wrong dQ", [n, e, p, q, dp, &dq_wrong, qinv]),
        ("wrong qInv", [n, e, p, q, dp, dq, &qinv_wrong]),
        ("wrong e", [n, &e_wrong, p, q, dp, dq, qinv]),
        ("dP = p", [n, e, p, q, p, dq, qinv]),
        ("qInv = p", [n, e, p, q, dp, dq, p]),
        ("p = 1", [n, e, &[1], q, dp, dq, qinv]),
        ("empty p", [n, e, &[], q, dp, dq, qinv]),
        ("p = n", [n, e, n, &[1], dp, dq, qinv]),
        ("p = n, q = n", [n, e, n, n, dp, dq, qinv]),
    ];
    let small_n = &n[n.len() - 64..];
    bad.push(("512-bit modulus", [small_n, e, p, q, dp, dq, qinv]));
    for (what, parts) in bad {
        assert_eq!(ok(parts), Err(InvalidPrivateKey), "{what}");
    }
}

#[test]
fn key_traits() {
    let key = keys()[0].key();
    let copy = key.clone();
    assert_eq!(copy.public_key(), key.public_key());
    let text = std::format!("{key:?}");
    assert!(text.starts_with("PrivateKey { public: PublicKey"), "{text}");
    assert!(!text.contains(&hex(&keys()[0].parts[2])[..16]));
    assert_eq!(InvalidPrivateKey.to_string(), "invalid RSA private key");
    let e: &dyn core::error::Error = &SignError::Entropy;
    assert!(e.source().is_some());
    assert!(SignError::Fault.to_string().contains("public key"));
}

/// Fills every request with the same bytes: the pattern, left-padded with
/// zeros or cut from the left to the requested length.
struct StuckRng(Vec<u8>);

impl crate::rand::EntropySource for StuckRng {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), crate::rand::EntropyError> {
        let p = &self.0;
        buf.fill(0);
        let n = p.len().min(buf.len());
        let (out, src) = (buf.len() - n, p.len() - n);
        buf[out..].copy_from_slice(&p[src..]);
        Ok(())
    }
}

#[test]
fn a_stuck_entropy_source_is_reported_not_looped_on() {
    let keys = keys();
    let k = &keys[1];
    let key = k.key();
    let d = sha256(b"abc");
    // zeros, and a value at or above n, are always rejected as blinding
    // factors; p is accepted but r b = p^2 has no inverse modulo n
    let p = k.parts[2].clone();
    for pattern in [vec![0u8], vec![0xff; key.modulus_len()], p] {
        let mut sig = vec![0x33u8; key.modulus_len()];
        let got = key.sign_pkcs1v15::<Sha256>(&d, &mut StuckRng(pattern.clone()), &mut sig);
        assert_eq!(got, Err(SignError::Entropy), "{}", hex(&pattern[..1]));
        assert_eq!(sig, vec![0x33u8; key.modulus_len()]);
    }
}

#[test]
fn pss_edge_keys_take_both_encoding_paths() {
    for k in keys()
        .iter()
        .filter(|k| PSS_EDGE_KEYS.contains(&k.name.as_str()))
    {
        let bits = k.key().public_key().modulus.modulus().bits();
        let em_bits = bits - 1;
        let k_len = bits.div_ceil(8);
        match k.name.as_str() {
            "uneven1041" => assert_eq!(em_bits.div_ceil(8), k_len - 1),
            _ => assert_ne!(8 * em_bits.div_ceil(8) - em_bits, 0),
        }
        for scheme in ["pssh", "pssfixed"] {
            let n = k.sigs.iter().filter(|s| s.1 == scheme).count();
            assert_eq!(n, 3, "{} {scheme}", k.name);
        }
    }
}

/// Recurses `depth` frames of a 512-byte pad each, then runs `work`;
/// returns the address of the deepest pad.
#[inline(never)]
fn descend(depth: usize, work: &mut dyn FnMut()) -> usize {
    let pad = core::hint::black_box([0u8; 512]);
    let addr = if depth == 0 {
        work();
        core::ptr::addr_of!(pad) as usize
    } else {
        descend(depth - 1, work)
    };
    core::hint::black_box(&pad);
    addr
}

/// Measures the stack the signing path needs. On a thread with 1 MiB of
/// stack, recurses `RSA_STACK_DEPTH` padded frames and then, by
/// `RSA_STACK_MODE`, does nothing (`none`), builds the 4096-bit key and
/// signs with it (`full`: PSS with SHA-512 and a 64-byte salt, then
/// PKCS#1 v1.5), or only signs with a key built beforehand (`sign`). Too
/// deep a recursion aborts the process with a stack overflow; the deepest
/// passing depth of `none` minus that of a mode, times the printed frame
/// size, is that mode's peak.
#[test]
#[ignore]
fn stack_probe() {
    let var = |name| std::env::var(name).unwrap_or_default();
    let depth: usize = var("RSA_STACK_DEPTH").parse().unwrap_or(0);
    let mode = var("RSA_STACK_MODE");
    let k = keys()
        .into_iter()
        .find(|k| k.name == "openssl4096")
        .unwrap();
    let prebuilt = std::boxed::Box::new(k.key());
    let parts = k.parts;
    let sign_with = |key: &PrivateKey| {
        let mut sig = vec![0u8; key.modulus_len()];
        let mut rng = TestRng(11);
        let d = sha512(b"abc");
        key.sign_pss::<Sha512>(&d, 64, &mut rng, &mut sig).unwrap();
        key.sign_pkcs1v15::<Sha512>(&d, &mut rng, &mut sig).unwrap();
    };
    let mut work = move || match mode.as_str() {
        "full" => {
            let [n, e, p, q, dp, dq, qinv] = &parts;
            sign_with(&PrivateKey::new(n, e, p, q, dp, dq, qinv).unwrap());
        }
        "sign" => sign_with(&prebuilt),
        _ => {}
    };
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            let frame = descend(0, &mut || {}) - descend(1, &mut || {});
            std::println!("frame {frame}");
            descend(depth, &mut work);
        })
        .unwrap()
        .join()
        .unwrap();
}

/// Prints this code's fixed-salt PSS signatures for checking with
/// OpenSSL: `cargo test -p torajs-crypto --release dump_pss_fixed --
/// --ignored --nocapture`.
#[test]
#[ignore]
fn dump_pss_fixed() {
    let mut rng = TestRng(5);
    let wanted = |name: &str| name.starts_with("openssl") || PSS_EDGE_KEYS.contains(&name);
    for k in keys().iter().filter(|k| wanted(&k.name)) {
        let key = k.key();
        for h in ["sha256", "sha384", "sha512"] {
            if let Ok(sig) = sign(&key, h, "pssfixed", &mut rng) {
                std::println!("{} {h} {}", k.name, hex(&sig));
            }
        }
    }
}
