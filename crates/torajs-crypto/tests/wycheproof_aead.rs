//! Project Wycheproof vectors for AES-GCM and ChaCha20-Poly1305
//! (tests/data, Apache-2.0).
//!
//! Every vector runs on the portable code and, where the CPU has one, on
//! the hardware path (picked from run-time detected features). Both runners count the tests against
//! `numberOfTests`, so a parser that silently skips a group fails.

mod json;

use json::{Json, unhex};
use torajs_crypto::Aead;
use torajs_crypto::aead::{AeadError, TAG_LEN};
use torajs_crypto::chacha20poly1305::ChaCha20Poly1305;
use torajs_crypto::cpu::CpuFeatures;
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use torajs_crypto::cpu::Feature;
use torajs_crypto::gcm::{Aes128Gcm, Aes192Gcm, Aes256Gcm};

fn load(name: &str) -> Json {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    Json::parse(&std::fs::read_to_string(&path).expect("read vector file"))
}

struct Vector {
    id: f64,
    key: Vec<u8>,
    iv: Vec<u8>,
    aad: Vec<u8>,
    msg: Vec<u8>,
    ct: Vec<u8>,
    tag: Vec<u8>,
    valid: bool,
}

/// Calls `run` for every test of `file` and checks the count.
fn each(file: &str, mut run: impl FnMut(&Vector)) {
    let doc = load(file);
    let mut ran = 0;
    for group in doc.get("testGroups").arr() {
        assert_eq!(group.get("tagSize").num(), 128.0, "{file}: tag size");
        for t in group.get("tests").arr() {
            let id = t.get("tcId").num();
            let v = Vector {
                id,
                key: unhex(t.get("key").str()),
                iv: unhex(t.get("iv").str()),
                aad: unhex(t.get("aad").str()),
                msg: unhex(t.get("msg").str()),
                ct: unhex(t.get("ct").str()),
                tag: unhex(t.get("tag").str()),
                valid: match t.get("result").str() {
                    "valid" => true,
                    "invalid" => false,
                    other => panic!("{file} #{id}: unexpected result {other}"),
                },
            };
            run(&v);
            ran += 1;
        }
    }
    assert_eq!(ran, doc.get("numberOfTests").num() as usize, "{file}");
}

/// Checks one vector against a seal and an open function.
fn check(
    v: &Vector,
    seal: impl Fn(&mut [u8]) -> Result<[u8; TAG_LEN], AeadError>,
    open: impl Fn(&mut [u8], &[u8; TAG_LEN]) -> Result<(), AeadError>,
) {
    let id = v.id;
    let Ok(want_tag) = <[u8; TAG_LEN]>::try_from(&v.tag[..]) else {
        // a tag of another length cannot be passed to `open`
        assert!(
            !v.valid,
            "#{id}: valid vector with a {}-byte tag",
            v.tag.len()
        );
        return;
    };
    let mut buf = v.ct.clone();
    let opened = open(&mut buf, &want_tag);
    if v.valid {
        assert_eq!(opened, Ok(()), "#{id}: open");
        assert_eq!(buf, v.msg, "#{id}: plaintext");
        let mut buf = v.msg.clone();
        let tag = seal(&mut buf).expect("seal");
        assert_eq!(buf, v.ct, "#{id}: ciphertext");
        assert_eq!(tag, want_tag, "#{id}: tag");
    } else {
        assert_eq!(opened, Err(AeadError), "#{id}: invalid vector accepted");
        assert!(buf.iter().all(|&b| b == 0), "#{id}: buffer not wiped");
    }
}

/// Portable, the build's own features, and the run-time detected ones:
/// test builds carry no `-C target-feature`, so only the last reaches the
/// hardware engines on a Linux runner.
fn cpus() -> [CpuFeatures; 3] {
    [
        CpuFeatures::portable(),
        CpuFeatures::compile_time(),
        detected(),
    ]
}

fn detected() -> CpuFeatures {
    #[allow(unused_mut)]
    let mut cpu = CpuFeatures::compile_time();
    #[cfg(target_arch = "x86_64")]
    for (on, f) in [
        (std::is_x86_feature_detected!("aes"), Feature::X86Aes),
        (
            std::is_x86_feature_detected!("pclmulqdq"),
            Feature::X86Pclmulqdq,
        ),
        (std::is_x86_feature_detected!("ssse3"), Feature::X86Ssse3),
    ] {
        if on {
            // SAFETY: the feature was just detected on this CPU.
            cpu = unsafe { cpu.with(f) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    for (on, f) in [
        (
            std::arch::is_aarch64_feature_detected!("aes"),
            Feature::Aarch64Aes,
        ),
        (
            std::arch::is_aarch64_feature_detected!("pmull"),
            Feature::Aarch64Pmull,
        ),
        (
            std::arch::is_aarch64_feature_detected!("neon"),
            Feature::Aarch64Neon,
        ),
    ] {
        if on {
            // SAFETY: the feature was just detected on this CPU.
            cpu = unsafe { cpu.with(f) };
        }
    }
    cpu
}

/// Runs one vector on a key type through both the any-length IV methods
/// and, for 12-byte IVs, the [`Aead`] methods.
macro_rules! gcm_vector {
    ($ty:ty, $v:expr, $cpu:expr) => {{
        let v: &Vector = $v;
        let k = <$ty>::new(v.key[..].try_into().unwrap(), $cpu);
        let (iv, aad) = (&v.iv, &v.aad);
        check(
            v,
            |b| k.seal_with_iv(iv, aad, b),
            |b, t| k.open_with_iv(iv, aad, b, t),
        );
        if let Ok(nonce) = <&[u8; 12]>::try_from(&iv[..]) {
            check(
                v,
                |b| k.seal(nonce, aad, b),
                |b, t| k.open(nonce, aad, b, t),
            );
        }
        if iv.is_empty() {
            // SP 800-38D requires a non-empty IV; sealing refuses it too
            let mut buf = v.msg.clone();
            assert_eq!(k.seal_with_iv(iv, aad, &mut buf), Err(AeadError));
            assert_eq!(buf, v.msg);
        }
    }};
}

#[test]
fn aes_gcm() {
    let mut by_key = [0usize; 3];
    each("aes_gcm_test.json", |v| {
        for cpu in cpus() {
            match v.key.len() {
                16 => gcm_vector!(Aes128Gcm, v, cpu),
                24 => gcm_vector!(Aes192Gcm, v, cpu),
                32 => gcm_vector!(Aes256Gcm, v, cpu),
                n => panic!("#{}: key length {n}", v.id),
            }
        }
        by_key[v.key.len() / 8 - 2] += 1;
    });
    assert_eq!(by_key, [108, 103, 105]);
}

#[test]
fn chacha20_poly1305() {
    let mut wrong_nonce = 0;
    each("chacha20_poly1305_test.json", |v| {
        let Ok(nonce) = <&[u8; 12]>::try_from(&v.iv[..]) else {
            // the API only takes 96-bit nonces, so these cannot be passed
            assert!(
                !v.valid,
                "#{}: valid vector with a {}-byte nonce",
                v.id,
                v.iv.len()
            );
            wrong_nonce += 1;
            return;
        };
        for cpu in cpus() {
            let key = ChaCha20Poly1305::new(v.key[..].try_into().unwrap(), cpu);
            check(
                v,
                |b| key.seal(nonce, &v.aad, b),
                |b, t| key.open(nonce, &v.aad, b, t),
            );
        }
    });
    assert_eq!(wrong_nonce, 9);
}
