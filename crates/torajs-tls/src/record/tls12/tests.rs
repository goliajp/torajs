extern crate std;

use std::vec;
use std::vec::Vec;

use torajs_crypto::Aead;
use torajs_crypto::chacha20poly1305::ChaCha20Poly1305;
use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::gcm::Aes128Gcm;

use super::Tls12Cipher;
use crate::conn::Protect;
use crate::error::Error;
use crate::record::{AeadAlgorithm, ContentType, MAX_PLAINTEXT_LEN};

const CPU: CpuFeatures = CpuFeatures::compile_time();
const KEY: [u8; 16] = [0x11; 16];
const KEY32: [u8; 32] = [0x33; 32];
const SALT: [u8; 4] = [0xa0, 0xa1, 0xa2, 0xa3];
const IV12: [u8; 12] = [
    0xb0, 0xb1, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xbb,
];

fn gcm() -> Tls12Cipher {
    Tls12Cipher::new(AeadAlgorithm::Aes128Gcm, &KEY, &SALT, CPU).unwrap()
}

fn chacha() -> Tls12Cipher {
    Tls12Cipher::new(AeadAlgorithm::ChaCha20Poly1305, &KEY32, &IV12, CPU).unwrap()
}

fn seal(c: &mut Tls12Cipher, content_type: ContentType, content: &[u8]) -> Vec<u8> {
    let mut buf = vec![0u8; content.len() + 64];
    let at = c.content_offset();
    buf[at..at + content.len()].copy_from_slice(content);
    let len = c.seal(content_type, &mut buf, content.len()).unwrap();
    buf.truncate(len);
    buf
}

fn aad(seq: u64, content_type: u8, len: usize) -> Vec<u8> {
    let mut aad = seq.to_be_bytes().to_vec();
    aad.extend_from_slice(&[content_type, 3, 3]);
    aad.extend_from_slice(&(len as u16).to_be_bytes());
    aad
}

#[test]
fn an_aes_gcm_record_is_salt_and_explicit_nonce_over_the_rfc_5246_aad() {
    let mut c = gcm();
    seal(&mut c, ContentType::Handshake, b"first");
    let record = seal(&mut c, ContentType::ApplicationData, b"hello");

    // built by hand from RFC 5288 §3 and RFC 5246 §6.2.3.3
    let mut nonce = [0u8; 12];
    nonce[..4].copy_from_slice(&SALT);
    nonce[4..].copy_from_slice(&1u64.to_be_bytes());
    let mut body = b"hello".to_vec();
    let tag = Aes128Gcm::new(&KEY, CPU)
        .seal(&nonce, &aad(1, 23, 5), &mut body)
        .unwrap();
    let mut want = vec![23, 3, 3, 0, (8 + 5 + 16) as u8];
    want.extend_from_slice(&1u64.to_be_bytes());
    want.extend_from_slice(&body);
    want.extend_from_slice(&tag);
    assert_eq!(record, want);
    assert_eq!(c.sequence_number(), 2);
    assert_eq!((c.content_offset(), c.overhead()), (13, 29));
}

#[test]
fn a_chacha_record_is_the_iv_xor_the_sequence_number_with_no_explicit_part() {
    let mut c = chacha();
    seal(&mut c, ContentType::Handshake, b"first");
    let record = seal(&mut c, ContentType::Alert, &[1, 0]);

    let mut nonce = IV12;
    nonce[11] ^= 1;
    let mut body = vec![1u8, 0];
    let tag = ChaCha20Poly1305::new(&KEY32, CPU)
        .seal(&nonce, &aad(1, 21, 2), &mut body)
        .unwrap();
    let mut want = vec![21, 3, 3, 0, 2 + 16];
    want.extend_from_slice(&body);
    want.extend_from_slice(&tag);
    assert_eq!(record, want);
    assert_eq!((c.content_offset(), c.overhead()), (5, 21));
}

#[test]
fn records_open_under_the_same_key_and_iv() {
    for (mut tx, mut rx) in [(gcm(), gcm()), (chacha(), chacha())] {
        for content in [&b"one"[..], b"", &[7; MAX_PLAINTEXT_LEN]] {
            let mut record = seal(&mut tx, ContentType::ApplicationData, content);
            let opened = rx.open(&mut record).unwrap();
            assert_eq!(opened.content_type, ContentType::ApplicationData);
            assert_eq!(&record[opened.range], content);
        }
        assert_eq!(rx.sequence_number(), 3);
    }
}

#[test]
fn the_explicit_nonce_is_read_from_the_record_not_assumed() {
    // a peer may put any explicit part in its records; the receiver takes it
    let mut nonce = [0u8; 12];
    nonce[..4].copy_from_slice(&SALT);
    nonce[4..].copy_from_slice(&[9; 8]);
    let mut body = b"data".to_vec();
    let tag = Aes128Gcm::new(&KEY, CPU)
        .seal(&nonce, &aad(0, 23, 4), &mut body)
        .unwrap();
    let mut record = vec![23, 3, 3, 0, 28];
    record.extend_from_slice(&[9; 8]);
    record.extend_from_slice(&body);
    record.extend_from_slice(&tag);
    let opened = gcm().open(&mut record).unwrap();
    assert_eq!(&record[opened.range], b"data");
}

#[test]
fn a_changed_byte_fails_and_closes_the_cipher() {
    let mut tx = gcm();
    let good = seal(&mut tx, ContentType::ApplicationData, b"secret");
    for at in [0, 6, 14, good.len() - 1] {
        let mut record = good.clone();
        record[at] ^= 1;
        let mut rx = gcm();
        assert_eq!(rx.open(&mut record), Err(Error::BadRecordMac), "{at}");
        let mut again = good.clone();
        assert_eq!(rx.open(&mut again), Err(Error::BadRecordMac));
    }
}

#[test]
fn the_aad_takes_version_0x0303_whatever_the_header_says() {
    // authenticated under version 0x0302: refused even with 0x0302 in the header
    let mut nonce = [0u8; 12];
    nonce[..4].copy_from_slice(&SALT);
    let mut aad = aad(0, 23, 4);
    aad[10] = 2;
    let mut body = b"data".to_vec();
    let tag = Aes128Gcm::new(&KEY, CPU)
        .seal(&nonce, &aad, &mut body)
        .unwrap();
    let mut record = vec![23, 3, 2, 0, 28];
    record.extend_from_slice(&[0; 8]);
    record.extend_from_slice(&body);
    record.extend_from_slice(&tag);
    assert_eq!(gcm().open(&mut record), Err(Error::BadRecordMac));
}

#[test]
fn short_long_empty_and_misplaced_records_are_refused() {
    // shorter than the explicit part and the tag
    let mut record = vec![23, 3, 3, 0, 23];
    record.extend_from_slice(&[0; 23]);
    assert_eq!(gcm().open(&mut record), Err(Error::BadRecordMac));
    // a header longer than the bytes given
    assert_eq!(
        gcm().open(&mut [23, 3, 3, 0, 40, 0]),
        Err(Error::DecodeError)
    );
    // change_cipher_spec is never protected
    assert_eq!(
        gcm().open(&mut [20, 3, 3, 0, 1, 1]),
        Err(Error::UnexpectedContentType)
    );
    // a handshake record whose content is empty, authenticated
    let mut c = chacha();
    let mut nonce = IV12;
    nonce[11] ^= 0;
    let tag = ChaCha20Poly1305::new(&KEY32, CPU)
        .seal(&nonce, &aad(0, 22, 0), &mut [])
        .unwrap();
    let mut record = vec![22, 3, 3, 0, 16];
    record.extend_from_slice(&tag);
    assert_eq!(c.open(&mut record), Err(Error::EmptyFragment));
    // content longer than 2^14
    let mut record = vec![0u8; 5 + 8 + MAX_PLAINTEXT_LEN + 1 + 16];
    record[..5].copy_from_slice(&[23, 3, 3, 0x40, 0x19]);
    assert_eq!(gcm().open(&mut record), Err(Error::RecordOverflow));
}

#[test]
fn sealing_refuses_what_tls_1_2_never_protects() {
    let mut c = gcm();
    let mut buf = [0u8; 64];
    assert_eq!(
        c.seal(ContentType::ChangeCipherSpec, &mut buf, 1),
        Err(Error::UnexpectedContentType)
    );
    assert_eq!(
        c.seal(ContentType::Handshake, &mut buf, 0),
        Err(Error::EmptyFragment)
    );
    assert_eq!(
        c.seal(ContentType::Handshake, &mut buf, 40),
        Err(Error::BufferTooSmall)
    );
    let mut big = vec![0u8; MAX_PLAINTEXT_LEN + 64];
    assert_eq!(
        c.seal(
            ContentType::ApplicationData,
            &mut big,
            MAX_PLAINTEXT_LEN + 1
        ),
        Err(Error::MessageTooLong)
    );
    assert_eq!(c.sequence_number(), 0);
}

#[test]
fn the_last_sequence_number_is_never_used() {
    for mut c in [gcm(), chacha()] {
        c.set_sequence_number(u64::MAX);
        let mut buf = [0u8; 64];
        assert_eq!(
            c.seal(ContentType::ApplicationData, &mut buf, 1),
            Err(Error::SequenceExhausted)
        );
    }
}

#[test]
fn keys_and_ivs_of_the_wrong_length_are_refused() {
    let new = |aead, key: &[u8], iv: &[u8]| Tls12Cipher::new(aead, key, iv, CPU).err();
    assert_eq!(
        new(AeadAlgorithm::Aes128Gcm, &KEY32, &SALT),
        Some(Error::BufferTooSmall)
    );
    assert_eq!(
        new(AeadAlgorithm::Aes256Gcm, &KEY32, &IV12),
        Some(Error::BufferTooSmall)
    );
    assert_eq!(
        new(AeadAlgorithm::ChaCha20Poly1305, &KEY32, &SALT),
        Some(Error::BufferTooSmall)
    );
    assert_eq!(new(AeadAlgorithm::Aes256Gcm, &KEY32, &SALT), None);
}
