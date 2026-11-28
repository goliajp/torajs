//! Project Wycheproof vectors for AES-CBC with PKCS#7 padding (tests/data,
//! Apache-2.0), run on the AES block cipher.
//!
//! The crate has no CBC mode; the one here is written on `encrypt_block`
//! and `decrypt_blocks` the way a caller would. Every vector runs on the
//! portable code and with the run-time detected CPU features. The runner
//! counts the tests against `numberOfTests`, so a parser that silently
//! skips a group fails.

mod json;

use json::{Json, unhex};
use torajs_crypto::aes::{Aes128, Aes192, Aes256, BLOCK_LEN};
use torajs_crypto::cpu::CpuFeatures;
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use torajs_crypto::cpu::Feature;

type Block = [u8; BLOCK_LEN];

fn detected() -> CpuFeatures {
    #[allow(unused_mut)]
    let mut cpu = CpuFeatures::compile_time();
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("aes") {
        // SAFETY: the feature was just detected on this CPU.
        cpu = unsafe { cpu.with(Feature::X86Aes) };
    }
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("aes") {
        // SAFETY: the feature was just detected on this CPU.
        cpu = unsafe { cpu.with(Feature::Aarch64Aes) };
    }
    cpu
}

fn xor(block: &mut Block, with: &Block) {
    for (b, w) in block.iter_mut().zip(with) {
        *b ^= w;
    }
}

/// CBC encryption of `msg` under PKCS#7 padding.
fn cbc_encrypt(encrypt_block: impl Fn(&mut Block), iv: &Block, msg: &[u8]) -> Vec<u8> {
    let pad = BLOCK_LEN - msg.len() % BLOCK_LEN;
    let mut data = msg.to_vec();
    data.resize(msg.len() + pad, pad as u8);
    let mut prev = *iv;
    for block in data.as_chunks_mut::<BLOCK_LEN>().0 {
        xor(block, &prev);
        encrypt_block(block);
        prev = *block;
    }
    data
}

/// CBC decryption; `None` when the ciphertext is not a positive number of
/// whole blocks or the padding is malformed.
fn cbc_decrypt(decrypt_blocks: impl Fn(&mut [Block]), iv: &Block, ct: &[u8]) -> Option<Vec<u8>> {
    let (cipher, rest) = ct.as_chunks::<BLOCK_LEN>();
    if cipher.is_empty() || !rest.is_empty() {
        return None;
    }
    let mut plain = cipher.to_vec();
    decrypt_blocks(&mut plain);
    for (block, prev) in plain.iter_mut().zip(core::iter::once(iv).chain(cipher)) {
        xor(block, prev);
    }
    let mut out = plain.as_flattened().to_vec();
    let pad = usize::from(*out.last()?);
    if !(1..=BLOCK_LEN).contains(&pad)
        || out[out.len() - pad..]
            .iter()
            .any(|&b| usize::from(b) != pad)
    {
        return None;
    }
    out.truncate(out.len() - pad);
    Some(out)
}

#[test]
fn aes_cbc_pkcs5() {
    let path = format!(
        "{}/tests/data/aes_cbc_pkcs5_test.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let doc = Json::parse(&std::fs::read_to_string(&path).expect("read vector file"));
    let (mut valid, mut invalid) = (0, 0);
    for group in doc.get("testGroups").arr() {
        assert_eq!(group.get("ivSize").num(), 128.0);
        let key_bits = group.get("keySize").num() as usize;
        for t in group.get("tests").arr() {
            let id = t.get("tcId").num();
            let key = unhex(t.get("key").str());
            assert_eq!(key.len() * 8, key_bits, "#{id}");
            let iv: Block = unhex(t.get("iv").str()).try_into().unwrap();
            let msg = unhex(t.get("msg").str());
            let ct = unhex(t.get("ct").str());
            let is_valid = match t.get("result").str() {
                "valid" => true,
                "invalid" => false,
                other => panic!("#{id}: unexpected result {other}"),
            };
            for cpu in [CpuFeatures::portable(), detected()] {
                macro_rules! run {
                    ($ty:ident) => {{
                        let aes = $ty::new(key[..].try_into().unwrap(), cpu);
                        let got = cbc_decrypt(|b| aes.decrypt_blocks(b), &iv, &ct);
                        if is_valid {
                            assert_eq!(got.as_deref(), Some(&msg[..]), "#{id} decrypts");
                            let sealed = cbc_encrypt(|b| aes.encrypt_block(b), &iv, &msg);
                            assert_eq!(sealed, ct, "#{id} encrypts");
                        } else {
                            assert_eq!(got, None, "#{id} is accepted");
                        }
                    }};
                }
                match key_bits {
                    128 => run!(Aes128),
                    192 => run!(Aes192),
                    256 => run!(Aes256),
                    n => panic!("#{id}: key size {n}"),
                }
            }
            if is_valid {
                valid += 1;
            } else {
                invalid += 1;
            }
        }
    }
    assert_eq!(valid + invalid, doc.get("numberOfTests").num() as usize);
    assert!(valid > 0 && invalid > 0);
    println!("aes-cbc-pkcs5 vectors: {valid} valid, {invalid} invalid");
}
