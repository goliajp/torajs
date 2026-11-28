//! Keys from Project Wycheproof `ecdh_secp256r1_test.json` and
//! `ecdh_secp384r1_test.json` (Apache-2.0): a decoded key must give the
//! file's shared secret. The whole files run in `tests/spki_wycheproof.rs`
//! through `verify_signature`.

use torajs_crypto::{p256, p384};

use super::{PublicKey, parse};
use crate::Error;

fn unhex(s: &str) -> std::vec::Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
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
    let d = p256::SecretKey::from_bytes(&unhex(P256_PRIVATE).try_into().unwrap()).unwrap();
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
    let d = p384::SecretKey::from_bytes(&unhex(P384_PRIVATE).try_into().unwrap()).unwrap();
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
