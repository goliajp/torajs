//! The vectors below were made with Python's integers (prime search,
//! `pow`), independently of the code under test; the moduli have bit
//! lengths that are not multiples of 64 or of 8. The Wycheproof files in
//! `tests/` cover 2048, 3072 and 4096 bits.

use super::*;
use crate::sha2::{Sha256, Sha384, Sha512, sha256};
use crate::testutil::unhex;
use std::format;
use std::vec;
use std::vec::Vec;

struct Vector {
    e: u64,
    n: &'static str,
    sig: &'static str,
}

/// 1024-bit modulus, e = 65537, SHA-256 of "abc".
const K1024: Vector = Vector {
    e: 65537,
    n: "cb840ae404e8519a0c9afb8f70c1e006894b4d9dfdc12b466577eff23729624f\
         bb7455c826eda7b683de87fbe36648ae123fd34bfee024a9311ca2bf11156aa0\
         a9c334e0465d6ab231395e78ef29b8a9b97c71a8abfd0c4b30b2339cb6f6c707\
         768c23c1b74c7ae3a6e1456ef4327258ebde7e36c2bf4a6deceb38cee223ab17",
    sig: "43ffee0a56e4776feebb999ccfd9a6a2a66069592226a33a786813125ee39f82\
         1e3e8bfae4eca3de99f2ec0972717afb6f9bfc82c6884553b6a82c40949994da\
         c02181431b956604a63771c7e7a378e340f4c11a9942577c043dd75dcfb907f9\
         d252cd279425f85452dcfdb9383097fbe347ddf28ec7dfcdc51d43c2f044e91a",
};

/// 1031-bit modulus, e = 3, SHA-256 of "abc".
const K1031: Vector = Vector {
    e: 3,
    n: "5590fae0d293173886a3989d273e7493c6b55f322e3b4d451d8e0cd461d3a400\
         5967a32044c1d19da242679668e0ee5c3a1432aab680201e48426f5408c62b0e\
         d3d90abc0272b310c47b9284328b622895ea236cc2b4646756fbdfbf13829ce7\
         8c0221dce56f7f1e01e6c63f59561da312669860dfbcccc1c32552b0f6ce0954\
         7d",
    sig: "15db0435d03e5cca59618cb193ba25fc41c2455b60f383b73a6a4d6f4b7253e1\
         b673b7c535c78c44323cb15758ed8b9e9333d31d8d77325e86ad3a181ad3ca66\
         282ee2679af99f8317588d6da0e9169303fd8dcd303919a91a29b6392d959b90\
         df683a56fbd7312b86aaa8afe990b7f93df535d16f4c7a8ab99a1a9f02e753df\
         69",
};

/// 4095-bit modulus, e = 65537, SHA-256 of "abc".
const K4095: Vector = Vector {
    e: 65537,
    n: "5b752cd79042016396078d5d832975679521c5ea736855f2989b53bede609d29\
         c56be05095e603b94c8213aada85665f783fdc9d64b1c3dfe20ea1118cd91452\
         53c9fc99366ffe00280c94bccd79f876b519a1b6730249d8cab327c60b5713b9\
         44fcd7fd1c6e34cce059781922c45bc061581d5c1ee3b4f7b55aeb09dcf269da\
         15c29ed7db5188f02a9c891d908666153b11a1a4f6a6003e2754b0a2212b6d9e\
         d22723263e38c3321d6e397fada3113ba7174afe6d1253cc0b78121f30f1a169\
         37a1b92d5b600fde9b92d8ba76d6f09d750a8c12e6e42a34d08de25b421def31\
         b870c31411d32074b39d37d7d513272f4eb00ecdb272ec7626d4b9101b772c97\
         8e07448970f226d1e769f2e33706e84ba33bd5b50f141dccc2337cc758bf2aa5\
         654081546c2538c2a7d341623dae0438a58fa528529d946348b75d593bf893b7\
         eaa78de4b58d398fa8d421c2cbaa6547f12c92c0114f3f64e17ee4fcf92ac08e\
         aa4cecc0122e10f4f740ec5807119b6db29d15d966561f756feb65d41f339793\
         ee014558413860572fe9e06c770356b623cb425b96779626a35da70afb4239f5\
         ee1b24f892ce241ffb096a9982cf4cf8dfd9ae2a48142789b5d2c9ec67199331\
         579bd0de569016879df154367f6e5e49785a5673a06ac8b7a843f4d876b96532\
         582eb40bc33088c5fc5b2fa62638ff161e8f8a513e26679f137725f61ee8a425",
    sig: "018bcd688f6e50f441eed4a4e24ddd12ef1ac6c129f737b90c1498945fb56944\
         80c39cba5fde61f8a6cc3cf975700163ec4197cf1b937b3d026a01969d9012c3\
         94c8eb2ce00e4c717a90969c7aef095426995bcc920b01489f00317a184f17df\
         ff32f236f78ef06a5fb9de65ce8b1a2e46970d6126f32496b9b542c4ccdfd3c3\
         39ff78c5f87a9e94e23546d1d1a707a868b70646b727a77ac6815f3255c9e10f\
         6b371c75b82e98e8457e8d058f1966d41668c846b71845884d94a1f9cb80d3b9\
         663c5fbafd181a4c57799812b5111b43ab8d8acfea592d656c7e0d317636f815\
         3834cf1113d50fabfc811bb950da57680d9131a1e61d0abf34683b89dc922b3b\
         55c9889f7d42e860edebca910389c06a1d9fb6c7d47ebf4c7c546f604e1574fc\
         dcee674d8267d01cb5cb2e51ec1bc12f1778917b69294fec0882a5ba947d4982\
         2bd1e1dd1e611d48da4512e1a20c29a87920aed205ae80e196e3dd74d986d4cd\
         76d00445b6db29ac2e7222d677c5e3e3beb788476208cd95288d6178eb6032a2\
         6cb96558718c8a05ceb0efd1fc7ee878ff34705080f5bcbaab95f4a31545c2e9\
         2b36ec11ed9674e514b2d45e3e01ac77800b32369047fa22879d6e6a09ece3bc\
         dd5f8bb578443ba4b3c86ffc8474357e893aad92f96a26b6d4f149572c891654\
         d0a0676c5c51b45f91eef71fd2e10c4074715a2954e6981835986c15a86b38b1",
};

fn key(v: &Vector) -> PublicKey {
    PublicKey::new(&unhex(v.n), &v.e.to_be_bytes()).unwrap()
}

#[test]
fn digest_info_prefixes_are_the_rfc_8017_ones() {
    let rfc = [
        "3031300d060960864801650304020105000420",
        "3041300d060960864801650304020205000430",
        "3051300d060960864801650304020305000440",
    ];
    assert_eq!(header::<Sha256>(), unhex(rfc[0]));
    assert_eq!(header::<Sha384>(), unhex(rfc[1]));
    assert_eq!(header::<Sha512>(), unhex(rfc[2]));
}

fn header<D: Digest>() -> Vec<u8> {
    let mut out = vec![0u8; pkcs1v15::header_len::<D>()];
    pkcs1v15::digest_info_header::<D>(&mut out);
    out
}

#[test]
fn independent_vectors_verify() {
    for (v, bits) in [(&K1024, 1024), (&K1031, 1031), (&K4095, 4095)] {
        let key = key(v);
        let sig = unhex(v.sig);
        assert_eq!(key.modulus_len(), usize::div_ceil(bits, 8), "{bits}");
        let digest = sha256(b"abc");
        assert_eq!(
            key.verify_pkcs1v15::<Sha256>(&digest, &sig),
            Ok(()),
            "{bits}"
        );
        assert_eq!(
            key.verify_pkcs1v15::<Sha256>(&sha256(b"abd"), &sig),
            Err(InvalidSignature),
            "{bits}: other message"
        );
        // the same digest bytes under another DigestInfo
        let mut long = [0u8; 48];
        long[..32].copy_from_slice(&digest);
        assert_eq!(
            key.verify_pkcs1v15::<Sha384>(&long, &sig),
            Err(InvalidSignature)
        );
        for i in [0, sig.len() / 2, sig.len() - 1] {
            let mut bad = sig.clone();
            bad[i] ^= 1;
            assert_eq!(
                key.verify_pkcs1v15::<Sha256>(&digest, &bad),
                Err(InvalidSignature),
                "{bits}: byte {i} flipped"
            );
        }
    }
}

#[test]
fn signature_length_must_be_the_modulus_length() {
    let key = key(&K1031);
    let sig = unhex(K1031.sig);
    let digest = sha256(b"abc");
    // the same value one byte longer, with a leading zero
    let mut longer = Vec::from([0u8]);
    longer.extend_from_slice(&sig);
    for bad in [&longer[..], &sig[1..], &sig[..sig.len() - 1], &[]] {
        assert_eq!(
            key.verify_pkcs1v15::<Sha256>(&digest, bad),
            Err(InvalidSignature),
            "length {}",
            bad.len()
        );
    }
}

#[test]
fn signature_must_be_below_the_modulus() {
    let key = key(&K1024);
    let digest = sha256(b"abc");
    let n = unhex(K1024.n);
    // n itself and the largest value of k bytes are out of range; n - 1 is
    // in range and only fails to verify
    let mut nm1 = n.clone();
    *nm1.last_mut().unwrap() -= 1;
    for bad in [n.clone(), nm1, Vec::from([0xff; 128])] {
        assert_eq!(
            key.verify_pkcs1v15::<Sha256>(&digest, &bad),
            Err(InvalidSignature)
        );
    }
}

#[test]
fn public_key_checks() {
    let n = unhex(K1024.n);
    let e = [0x01, 0x00, 0x01];
    let ok = PublicKey::new(&n, &e).unwrap();
    // leading zeros in either field are ignored
    let mut padded = Vec::from([0u8, 0]);
    padded.extend_from_slice(&n);
    assert_eq!(
        PublicKey::new(&padded, &[0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1]),
        Ok(ok.clone())
    );
    assert_eq!(
        format!("{ok:?}"),
        "PublicKey { modulus_bits: 1024, exponent: 65537 }"
    );
    let mut even = n.clone();
    *even.last_mut().unwrap() &= 0xfe;
    let short = [0xffu8; 127];
    let mut odd_1023 = n.clone();
    odd_1023[0] = 0x7f;
    let mut too_long = Vec::from([0x01u8]);
    too_long.extend_from_slice(&[0xff; 512]);
    for bad_n in [
        &even[..],
        &short[..],
        &odd_1023[..],
        &too_long[..],
        &[],
        &[0; 200],
    ] {
        assert_eq!(PublicKey::new(bad_n, &e), Err(InvalidPublicKey));
    }
    for bad_e in [&[][..], &[0], &[1], &[2], &[0x01, 0x00, 0x00], &[1; 9]] {
        assert_eq!(
            PublicKey::new(&n, bad_e),
            Err(InvalidPublicKey),
            "{bad_e:?}"
        );
    }
    // the bounds themselves
    assert!(PublicKey::new(&[0xff; 512], &[3]).is_ok());
    assert!(PublicKey::new(&n, &[0xff; 8]).is_ok());
    assert!(PublicKey::new(&n, &[3]).is_ok());
}
