//! RSASSA-PSS vectors made with the OpenSSL command line tool, independently
//! of the code under test: keys of 1025 bits (the encoded message is one
//! byte shorter than the modulus) and 1031 bits (it is not, and its two top
//! bits must be zero), signatures of "abc".

use super::*;
use crate::sha2::{Sha256, Sha384, Sha512};
use crate::testutil::unhex;
use std::format;

const N1025: &str = "014647e4571f608a938653b37248c7359dafe913dcc520f87c5c696cdb1611fb\
    2b3711d5d7abfaf430e566e6de2bdfea34eb080f330a2c11c346a5f23cebd4cd\
    3613057633deaa998d9e2eb8d836fab7307a0aecc7e80686921c91d027a6e509\
    2b74ca4666293ad2cf1393d7fcb2eaaae4ecdab182921e0233a22b94ca9d9a4d\
    1f";

const N1031: &str = "5d946584a2bf8ea8d2b059bbe5948d7135b764e7a7b8a75fc2b98e8319eef06b\
    866de60b2adf5639142e1ad8fa7e23229f335b4999d1e0028f1e28f10409aaab\
    51e9c840ae02a6ed21a5b16143977e6056b6a77212b7e4f72128ac42a3f1889e\
    3dab179589bbdbf236cc7fb2a1cdd92d25ac75a40a52708f63ab3946f78f497d\
    69";

struct Vector {
    bits: usize,
    salt_len: usize,
    sig: &'static str,
}

/// 1025-bit key, SHA-256, 32-byte salt.
const P1025_SHA256_32: Vector = Vector {
    bits: 1025,
    salt_len: 32,
    sig: "00a2e3156085ba29843715c8896178258964a5a6c63241a9e998e820c5512e82\
         4a8b5b7edea44c3f2b68958a566abcd4bea5d838102223336aa70c1ea6ceeac1\
         7862db4f16ed495473e35876a058556d33e460e0d838818aa7416dc08a0bca44\
         90c56d1d6bc52c350dccc5b3618815cc354604bfb2f06ef15f457b54c0ee886d\
         82",
};

/// 1025-bit key, SHA-512, 62-byte salt.
const P1025_SHA512_62: Vector = Vector {
    bits: 1025,
    salt_len: 62,
    sig: "0065f0e18816c13e2f3ddc754bd4e309510374ed1228d72cd77bf2805160f05f\
         79f344d731efe786e5b27d9d8cc2ca39edaf422a1ee1eba0b3eb28ae3a2b4948\
         e8b4b58300f7d0ba07eefe8aa78b2c23d6efe03153741edcda03c1c59c192805\
         5c41a4533e0a6065360859c223d4eca196f93cb07f6e4fd6fb050592f8eb4b72\
         c8",
};

/// 1025-bit key, SHA-384, 0-byte salt.
const P1025_SHA384_0: Vector = Vector {
    bits: 1025,
    salt_len: 0,
    sig: "00b23348d02a617da2824dcf8b0b35314e4b1107faeef3692230bf1071676a0f\
         6b3b9ebd971d0508d36868892bc1bff427e8c2060bccc59f7d8c478223aced8a\
         2d919bb27cad5d4ed135b1345ce9571e090e12e70726c85453bcb92a9c3d0efa\
         63c54d3670cb389e012bb2d1eacbadafbd91e89a3516bdfc75e49dadcbd6c0ca\
         b2",
};

/// 1031-bit key, SHA-384, 48-byte salt.
const P1031_SHA384_48: Vector = Vector {
    bits: 1031,
    salt_len: 48,
    sig: "0964c5fd661a2503c521fa083ed47cd6bdcc894976f89d7e7261f89da18ce818\
         16f554a632f48a14638710aec8ffa592b5e0ac523ad78cbac00ec6cd11f07fc1\
         59cdfdccb328c7e83ece0b7dee26ae8bfc70ebfcc7708964acff6763fe2c835b\
         dc99b78c009792225e961c3981cb2babe069a18d4b2d131a4e3a127240dbedc1\
         a4",
};

/// 1031-bit key, SHA-256, 0-byte salt.
const P1031_SHA256_0: Vector = Vector {
    bits: 1031,
    salt_len: 0,
    sig: "21cf896638a989ae744eaa1254f884c37ba1ef306fa2aa2432210bf1040df516\
         80d635f66266d57d9e6babfd51a90093407ae43564e66439b473d1374a9e4c23\
         23cff5f138ee6dd1451af662fb93d6c82ef2e861d2b0531fb843b4d1bd3c599e\
         7050571738fa091faba89dbfac5d403353a77096031c657e0473c23456abbad2\
         37",
};

/// 1031-bit key, SHA-512, 20-byte salt.
const P1031_SHA512_20: Vector = Vector {
    bits: 1031,
    salt_len: 20,
    sig: "54994272654654b19c25e11b690f7e9dce5594c854d5466aa70e9d371f1fb559\
         074e8127163d09b639599406f4cc8e4db2983405518f2515ac6554f87c8e452b\
         1ec2ff1f4094d581d5d1434bc990ec836dcd5d3a06a791cd16192a5c1ecdb9c4\
         500d1a925272e1fb656c27fd117f95313da272e4ff8aab6eb18758fd1cad1d41\
         ac",
};

/// 1031-bit key, SHA-256, 32-byte salt.
const P1031_SHA256_32: Vector = Vector {
    bits: 1031,
    salt_len: 32,
    sig: "0de090282a855896e349b2d77942227817f9ff90097aeaba409768a98a097762\
         c2bf1cf6bfca5e5fff1b4caa923c3d168666bdeb4265e5616050f0a4c45a839e\
         881ebe2017f25711c5c1c147810727c331bbb6495cf7bbc4c0a50ac30a6cc946\
         37405eb4dccc619b5340155524e594694c4ca2db3b7658afc83a89dd6d3c75a8\
         72",
};

/// The 1031-bit key: the encoded message of `P1031_SHA256_32` with bit 6
/// of its first byte set, one of the two bits of maskedDB above emBits,
/// signed with the private key. Unmasking clears that bit again, so only
/// the check on maskedDB itself rejects the signature.
const BIT6_SET: &str = "0bb9692b93957e3a1c33a925245ad00159b27414431c165633d50b467db1aab4\
    2136ee8414dad858c4a7b24aa2871419042c48745fb46f47fe0250ab71d6f636\
    e2caf94b0133111819c08cf97edd32f5a85203f7bf38a45531c6ec8997c750c8\
    529f361f08b6f8b051b07d0281af2f1909dc287557c9ccaf243194a334dc7742\
    61";

/// The 1025-bit key: the value of a valid encoded message plus 2^1024,
/// signed with the private key, so the low 128 bytes still verify.
const TOP_BIT_SET: &str = "01298c81a294268aff996496a5ea3ba6cbcf74cdd46bc64985560d0e43bfe959\
    f5ab52470b751e67da96dd08f22eab4c213834ea917cc23487f24a5cf7e5d15c\
    3b10eb43ff4f02633f8adca40c661500326bb48a3f3db0634dbf08ce0d1bd7ef\
    315174bd7f94d3ff7e751cb79afb10efe25036ec5c573d33482d3dd39031203b\
    47";

fn key(bits: usize) -> PublicKey {
    let n = if bits == 1025 { N1025 } else { N1031 };
    PublicKey::new(&unhex(n), &[0x01, 0x00, 0x01]).unwrap()
}

fn check<D: Digest>(v: &Vector) {
    let key = key(v.bits);
    let sig = unhex(v.sig);
    let digest = D::digest(b"abc");
    let id = format!("{} bits, salt {}", v.bits, v.salt_len);
    assert_eq!(
        key.verify_pss::<D>(&digest, v.salt_len, &sig),
        Ok(()),
        "{id}"
    );
    let wrong = D::digest(b"abd");
    assert_eq!(
        key.verify_pss::<D>(&wrong, v.salt_len, &sig),
        Err(InvalidSignature),
        "{id}: other message"
    );
    let near = [
        Some(v.salt_len + 1),
        v.salt_len.checked_sub(1),
        Some(usize::MAX),
    ];
    for salt_len in near.into_iter().flatten() {
        assert_eq!(
            key.verify_pss::<D>(&digest, salt_len, &sig),
            Err(InvalidSignature),
            "{id}: salt length {salt_len}"
        );
    }
    let mut flipped = sig.clone();
    *flipped.last_mut().unwrap() ^= 1;
    assert_eq!(
        key.verify_pss::<D>(&digest, v.salt_len, &flipped),
        Err(InvalidSignature),
        "{id}: flipped bit"
    );
}

#[test]
fn openssl_vectors_verify() {
    check::<Sha256>(&P1025_SHA256_32);
    check::<Sha512>(&P1025_SHA512_62);
    check::<Sha384>(&P1025_SHA384_0);
    check::<Sha384>(&P1031_SHA384_48);
    check::<Sha256>(&P1031_SHA256_0);
    check::<Sha512>(&P1031_SHA512_20);
    check::<Sha256>(&P1031_SHA256_32);
}

#[test]
fn salt_of_the_largest_length_verifies() {
    // emLen - hLen - 2 = 128 - 64 - 2
    assert_eq!(P1025_SHA512_62.salt_len, 62);
    let key = key(1025);
    let sig = unhex(P1025_SHA512_62.sig);
    let digest = Sha512::digest(b"abc");
    assert_eq!(key.verify_pss::<Sha512>(&digest, 62, &sig), Ok(()));
    assert_eq!(
        key.verify_pss::<Sha512>(&digest, 63, &sig),
        Err(InvalidSignature)
    );
}

#[test]
fn encoded_message_longer_than_em_len_is_rejected() {
    let key = key(1025);
    let sig = unhex(TOP_BIT_SET);
    assert_eq!(
        key.verify_pss::<Sha256>(&Sha256::digest(b"abc"), 32, &sig),
        Err(InvalidSignature)
    );
}

#[test]
fn masked_db_bit_above_em_bits_is_rejected() {
    let key = key(1031);
    let digest = Sha256::digest(b"abc");
    let valid = unhex(P1031_SHA256_32.sig);
    assert_eq!(key.verify_pss::<Sha256>(&digest, 32, &valid), Ok(()));
    let sig = unhex(BIT6_SET);
    assert_eq!(
        key.verify_pss::<Sha256>(&digest, 32, &sig),
        Err(InvalidSignature)
    );
}

#[test]
fn another_hash_does_not_verify() {
    let key = key(1031);
    let sig = unhex(P1031_SHA384_48.sig);
    let digest = Sha384::digest(b"abc");
    let mut as_512 = [0u8; 64];
    as_512[..48].copy_from_slice(&digest);
    assert_eq!(
        key.verify_pss::<Sha512>(&as_512, 48, &sig),
        Err(InvalidSignature)
    );
}
