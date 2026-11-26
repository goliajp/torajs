extern crate std;

use std::vec;
use std::vec::Vec;

use torajs_crypto::sha2::{Sha256, Sha384};

use super::prf;
use crate::key_schedule::HashAlgorithm;

include!("../../../tests/data/tls12_prf.rs");

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn run<H: HashAlgorithm>(secret: &str, label: &[u8], seed: &[&[u8]], len: usize) -> Vec<u8> {
    let mut out = vec![0u8; len];
    prf::<H>(&unhex(secret), label, seed, &mut out);
    out
}

#[test]
fn the_mailing_list_vectors_hold_for_sha256_and_sha384() {
    let want = unhex(SHA256_OUTPUT);
    let seed = unhex(SHA256_SEED);
    assert_eq!(
        run::<Sha256>(SHA256_SECRET, b"test label", &[&seed], want.len()),
        want
    );
    let want = unhex(SHA384_OUTPUT);
    let seed = unhex(SHA384_SEED);
    assert_eq!(
        run::<Sha384>(SHA384_SECRET, b"test label", &[&seed], want.len()),
        want
    );
}

#[test]
fn the_nist_master_secret_and_key_block_hold() {
    let (client, server) = (unhex(NIST_CLIENT_RANDOM), unhex(NIST_SERVER_RANDOM));
    let master = run::<Sha256>(NIST_PREMASTER, b"master secret", &[&client, &server], 48);
    assert_eq!(master, unhex(NIST_MASTER));
    let (server, client) = (unhex(NIST_KB_SERVER_RANDOM), unhex(NIST_KB_CLIENT_RANDOM));
    let want = unhex(NIST_KEY_BLOCK);
    let block = run::<Sha256>(
        NIST_MASTER,
        b"key expansion",
        &[&server, &client],
        want.len(),
    );
    assert_eq!(block, want);
}

#[test]
fn a_shorter_output_is_a_prefix_and_seed_parts_concatenate() {
    let seed = unhex(SHA256_SEED);
    let full = run::<Sha256>(SHA256_SECRET, b"test label", &[&seed], 100);
    for len in [0, 1, 12, 31, 32, 33, 64, 99] {
        let (a, b) = seed.split_at(len.min(seed.len()));
        assert_eq!(
            run::<Sha256>(SHA256_SECRET, b"test label", &[a, b], len),
            full[..len]
        );
    }
}
