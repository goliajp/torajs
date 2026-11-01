use super::{MAX_DER_LEN, PublicKey, SecretKey, Signature};
use crate::rand::EntropySource;
use crate::sha2::{sha256, sha384};
use crate::testutil::{TestRng, unhex};

/// The RFC 6979 A.2.6 key.
fn key() -> SecretKey {
    let x = unhex(
        "6b9d3dad2e1b8c1c05b19875b6659f4de23c3b667bf297ba\
         9aa47740787137d896d5724e4c70a825f872c9ea60d2edf5",
    );
    SecretKey::from_bytes(&x.try_into().unwrap()).unwrap()
}

#[test]
fn rfc6979_a26_sha384() {
    let d = key();
    let q = PublicKey::from_sec1(&unhex(
        "04ec3a4e415b4e19a4568618029f427fa5da9a8bc4ae92e02e06aae5286b300c64\
         def8f0ea9055866064a254515480bc138015d9b72d7d57244ea8ef9ac0c621896708\
         a59367f9dfb9f54ca84b3f1c9db1288b231c3ae0d4fe7344fd2533264720",
    ))
    .unwrap();
    assert_eq!(d.public_key(), q);
    let cases = [
        (
            "sample",
            "94edbb92a5ecb8aad4736e56c691916b3f88140666ce9fa7\
             3d64c4ea95ad133c81a648152e44acf96e36dd1e80fabe46",
            "99ef4aeb15f178cea1fe40db2603138f130e740a19624526\
             203b6351d0a3a94fa329c145786e679e7b82c71a38628ac8",
        ),
        (
            "test",
            "8203b63d3c853e8d77227fb377bcf7b7b772e97892a80f36\
             ab775d509d7a5feb0542a7f0812998da8f1dd3ca3cf023db",
            "ddd0760448d42d8a43af45af836fce4de8be06b485e9b61b\
             827c2f13173923e06a739f040649a667bf3b828246baa5a5",
        ),
    ];
    for (msg, r, s) in cases {
        let h = sha384(msg.as_bytes());
        let sig = d.sign_with_extra(&h, None);
        let expect = unhex(&std::format!("{r}{s}"));
        assert_eq!(&sig.to_bytes()[..], &expect[..], "{msg}");
        assert_eq!(q.verify(&h, &sig), Ok(()));
    }
}

#[test]
fn digest_shorter_than_the_scalar() {
    // HMAC-SHA-384 nonces over a SHA-256 digest (RFC 6979 §2.3.2 bits2int,
    // §2.3.4 bits2octets), from an independent implementation
    let d = key();
    let h = sha256(b"sample");
    let sig = d.sign_with_extra(&h, None);
    let expect = unhex(
        "e454a531a5674fd24dbf9503f732782c50e93ef0fd188a6f\
         e41af1f30c9451330ff226d61e89cb0b11e62fdc501e76a4\
         6243d35650cba065f0a4001ad0ca4ef03160665e9237815c\
         1bb2a576150446e5622228984b84f41827db839b6be132ad",
    );
    assert_eq!(&sig.to_bytes()[..], &expect[..]);
    assert_eq!(d.public_key().verify(&h, &sig), Ok(()));
}

#[test]
fn sign_then_verify() {
    let mut rng = TestRng(0x2545_f491_4f6c_dd1d);
    for i in 0..1000 {
        let d = SecretKey::generate(&mut rng).unwrap();
        let q = d.public_key();
        let mut buf = [0u8; 64];
        rng.fill(&mut buf).unwrap();
        let digest = &buf[..[32, 48, 64][i % 3]];
        let sig = d.sign(digest, &mut rng).unwrap();
        assert_eq!(q.verify(digest, &sig), Ok(()), "{i}");
        let mut der = [0u8; MAX_DER_LEN];
        assert_eq!(Signature::from_der(sig.to_der(&mut der)), Ok(sig));
    }
}
