use super::{MAX_DER_LEN, P256, PublicKey, SecretKey, Signature};
use crate::ec::Curve;
use crate::ec::mul::{into_affine, scalar_mul};
use crate::ec::point::Projective;
use crate::ec::sign::sign_with_nonces;
use crate::rand::{EntropyError, EntropySource};
use crate::sha2::{sha256, sha512};
use crate::testutil::{BrokenRng, TestRng, unhex};

/// The RFC 6979 A.2.5 key.
fn key() -> SecretKey {
    let x = unhex("c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721");
    SecretKey::from_bytes(&x.try_into().unwrap()).unwrap()
}

fn p1363(r: &str, s: &str) -> Signature {
    Signature::from_bytes(&unhex(&std::format!("{r}{s}")).try_into().unwrap()).unwrap()
}

#[test]
fn rfc6979_a25_sha256() {
    let d = key();
    let q = PublicKey::from_sec1(&unhex(
        "0460fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb6\
         7903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299",
    ))
    .unwrap();
    assert_eq!(d.public_key(), q);
    let cases = [
        (
            "sample",
            "efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716",
            "f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8",
        ),
        (
            "test",
            "f1abb023518351cd71d881567b1ea663ed3efcf6c5132b354f28d3b0b7d38367",
            "019f4113742a2b14bd25926b49c649155f267e60d3814b4c0cc84250e46f0083",
        ),
    ];
    for (msg, r, s) in cases {
        let h = sha256(msg.as_bytes());
        let sig = d.sign_with_extra(&h, None);
        assert_eq!(sig, p1363(r, s), "{msg}");
        assert_eq!(q.verify(&h, &sig), Ok(()));
    }
}

#[test]
fn additional_data_vector() {
    // from an independent implementation of RFC 6979 §3.6
    let extra: [u8; 32] = core::array::from_fn(|i| i as u8);
    let sig = key().sign_with_extra(&sha256(b"sample"), Some(&extra));
    let expect = p1363(
        "25404cfdb1228f680881e195dae0665f43f988c40cbc4e23927810d7c4635d74",
        "8f076e7b9ea4bde92fb16b5cf25d0d3656db01a6e19c885b53cb8754f1b819c3",
    );
    assert_eq!(sig, expect);
}

#[test]
fn digest_not_the_scalar_length() {
    // HMAC-SHA-256 nonces over digests longer and shorter than n (RFC 6979
    // §2.3.2 bits2int, §2.3.4 bits2octets), from independent implementations
    let d = key();
    let q = d.public_key();
    let sha1_sample = unhex("8151325dcdbae9e0ff95f9f9658432dbedfdb209");
    let cases = [
        (
            &sha512(b"sample")[..],
            "962705d612647b04822c6060f31270f4b4cd703f6ba8fc1308c2a562ee600fc0",
            "af713dc0b1a1423422198a0edbce3b096f25c8e47d80988880ff472e579ab61f",
        ),
        (
            &sha1_sample[..],
            "3eb8ddc0ac1950f0b92a1456308bc78543a8a76fee7e30cb95dd85ec5c92a6a6",
            "d959bae95c09890e31b848da6acb2b43e78ca545858900b67743ef3650061ef6",
        ),
    ];
    for (h, r, s) in cases {
        let sig = d.sign_with_extra(h, None);
        assert_eq!(sig, p1363(r, s), "{}", h.len());
        assert_eq!(q.verify(h, &sig), Ok(()));
    }
}

#[test]
fn zero_s_takes_the_next_nonce() {
    let order = &P256::ORDER;
    let d = [7u64, 0, 0, 0];
    let (k1, k2) = ([11u64, 0, 0, 0], [13u64, 0, 0, 0]);
    // with e = -r1 d, the first nonce gives s = e + r1 d = 0
    let (x, _) = into_affine(scalar_mul(&Projective::<P256, 4>::GENERATOR, &k1));
    let r1 = order.leave_mont(&order.enter_mont(&P256::FIELD.leave_mont(&x)));
    let r1d = order.mul(&r1, &order.enter_mont(&d));
    let e = order.sub(&[0; 4], &r1d);
    let mut calls = 0;
    let sig = sign_with_nonces::<P256, 4>(&d, &e, |k| {
        // a zero candidate (out of range) is skipped as well
        *k = [[0; 4], k1, k2][calls];
        calls += 1;
    });
    assert_eq!(calls, 3);
    let expect = sign_with_nonces::<P256, 4>(&d, &e, |k| *k = k2);
    assert_eq!(sig, expect);
    assert_ne!(sig.1, [0; 4]);
}

#[test]
fn sign_then_verify() {
    let mut rng = TestRng(0x9e37_79b9_7f4a_7c15);
    for i in 0..1000 {
        let d = SecretKey::generate(&mut rng).unwrap();
        let q = d.public_key();
        // short, exact and long digests
        let mut buf = [0u8; 48];
        rng.fill(&mut buf).unwrap();
        let digest = &buf[..[20, 32, 48][i % 3]];
        let sig = d.sign(digest, &mut rng).unwrap();
        assert_eq!(q.verify(digest, &sig), Ok(()), "{i}");
        let mut other = buf;
        other[0] ^= 1;
        assert!(q.verify(&other[..digest.len()], &sig).is_err(), "{i}");
        let mut der = [0u8; MAX_DER_LEN];
        assert_eq!(Signature::from_der(sig.to_der(&mut der)), Ok(sig));
    }
}

#[test]
fn randomized_signatures_differ() {
    let d = key();
    let h = sha256(b"sample");
    let mut rng = TestRng(1);
    let a = d.sign(&h, &mut rng).unwrap();
    let b = d.sign(&h, &mut rng).unwrap();
    assert_ne!(a, b);
    assert_ne!(a, d.sign_with_extra(&h, None));
    assert_eq!(d.sign(&h, &mut BrokenRng), Err(EntropyError));
}
