extern crate std;

use std::vec::Vec;

use torajs_crypto::sha2::{Sha256, Sha384};

use super::{MasterSecret, check_finished};
use crate::error::Error;
use crate::key_schedule::HashAlgorithm;
use crate::record::AeadAlgorithm;

include!("../../../tests/data/tls12_secrets.rs");

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

struct Case {
    session_hash: &'static str,
    finished_hash: &'static str,
    master: &'static str,
    client: &'static str,
    server: &'static str,
    blocks: [&'static str; 3],
}

fn check<H: HashAlgorithm>(case: &Case) {
    let master = MasterSecret::extended::<H>(&unhex(PREMASTER), &unhex(case.session_hash));
    assert_eq!(master.bytes[..], unhex(case.master)[..]);
    let hash = unhex(case.finished_hash);
    assert_eq!(
        master.verify_data::<H>(true, &hash)[..],
        unhex(case.client)[..]
    );
    assert_eq!(
        master.verify_data::<H>(false, &hash)[..],
        unhex(case.server)[..]
    );
    let server_random = unhex(SERVER_RANDOM).try_into().unwrap();
    let client_random = unhex(CLIENT_RANDOM).try_into().unwrap();
    let aeads = [
        AeadAlgorithm::Aes128Gcm,
        AeadAlgorithm::Aes256Gcm,
        AeadAlgorithm::ChaCha20Poly1305,
    ];
    for (aead, want) in aeads.into_iter().zip(case.blocks) {
        let block = master.key_block::<H>(aead, &server_random, &client_random);
        let parts = [
            block.client_key(),
            block.server_key(),
            block.client_iv(),
            block.server_iv(),
        ]
        .concat();
        assert_eq!(parts, unhex(want), "{aead:?}");
    }
}

#[test]
fn secrets_match_an_independent_implementation() {
    check::<Sha256>(&Case {
        session_hash: SHA256_SESSION_HASH,
        finished_hash: SHA256_FINISHED_HASH,
        master: SHA256_MASTER,
        client: SHA256_CLIENT_VERIFY_DATA,
        server: SHA256_SERVER_VERIFY_DATA,
        blocks: [
            SHA256_AES128_KEY_BLOCK,
            SHA256_AES256_KEY_BLOCK,
            SHA256_CHACHA_KEY_BLOCK,
        ],
    });
    check::<Sha384>(&Case {
        session_hash: SHA384_SESSION_HASH,
        finished_hash: SHA384_FINISHED_HASH,
        master: SHA384_MASTER,
        client: SHA384_CLIENT_VERIFY_DATA,
        server: SHA384_SERVER_VERIFY_DATA,
        blocks: [
            SHA384_AES128_KEY_BLOCK,
            SHA384_AES256_KEY_BLOCK,
            SHA384_CHACHA_KEY_BLOCK,
        ],
    });
}

#[test]
fn the_server_finished_is_checked_for_length_then_value() {
    let expected = [7u8; 12];
    assert_eq!(check_finished(&expected, &[7; 12]), Ok(()));
    assert_eq!(check_finished(&expected, &[7; 11]), Err(Error::DecodeError));
    assert_eq!(check_finished(&expected, &[7; 13]), Err(Error::DecodeError));
    let mut wrong = [7u8; 12];
    wrong[11] ^= 1;
    assert_eq!(check_finished(&expected, &wrong), Err(Error::BadFinished));
}
