use torajs_crypto::Aead;
use torajs_crypto::aead::TAG_LEN;
use torajs_crypto::cpu::CpuFeatures;

use super::{ContentType, Engine, HEADER_LEN, RecordCipher, RecordHeader};
use crate::Error;

const KEY: [u8; 16] = [0x42; 16];
const IV: [u8; 12] = [0x5a; 12];

fn pair_at(seq: u64) -> (RecordCipher, RecordCipher) {
    let cpu = CpuFeatures::portable();
    let mut sender = RecordCipher::aes_128_gcm(&KEY, &IV, cpu);
    let mut receiver = RecordCipher::aes_128_gcm(&KEY, &IV, cpu);
    sender.seq = seq;
    receiver.seq = seq;
    (sender, receiver)
}

#[test]
fn nonce_xors_the_sequence_number_into_the_low_bytes() {
    let (mut c, _) = pair_at(0x0102_0304_0506_0708);
    let nonce = c.nonce().unwrap();
    assert_eq!(
        nonce,
        [
            0x5a, 0x5a, 0x5a, 0x5a, 0x5b, 0x58, 0x59, 0x5e, 0x5f, 0x5c, 0x5d, 0x52
        ]
    );
    c.seq = 0;
    assert_eq!(c.nonce().unwrap(), IV);
}

#[test]
fn the_last_sequence_number_is_never_used() {
    let (mut sender, mut receiver) = pair_at(u64::MAX - 1);
    let mut buf = [0u8; 64];
    let len = sender
        .seal(ContentType::ApplicationData, &mut buf, 3, 0)
        .unwrap();
    assert_eq!(sender.sequence_number(), u64::MAX);
    receiver.open(&mut buf[..len]).unwrap();
    assert_eq!(receiver.sequence_number(), u64::MAX);

    let before = buf;
    assert_eq!(
        sender.seal(ContentType::ApplicationData, &mut buf, 3, 0),
        Err(Error::SequenceExhausted)
    );
    assert_eq!(buf, before, "a refused seal writes nothing");
    assert_eq!(
        receiver.open(&mut buf[..len]),
        Err(Error::SequenceExhausted)
    );
    assert_eq!(Error::SequenceExhausted.alert(), None);
    assert_eq!(sender.sequence_number(), u64::MAX);
}

#[test]
fn a_failed_open_closes_the_cipher() {
    let (mut sender, mut receiver) = pair_at(7);
    let mut buf = [0u8; 64];
    buf[HEADER_LEN..HEADER_LEN + 2].copy_from_slice(b"hi");
    let len = sender
        .seal(ContentType::ApplicationData, &mut buf, 2, 0)
        .unwrap();
    let good = buf;
    buf[HEADER_LEN] ^= 1;
    assert_eq!(receiver.open(&mut buf[..len]), Err(Error::BadRecordMac));
    assert_eq!(receiver.sequence_number(), 7);
    // the intact record no longer opens, and is left as it was
    buf = good;
    assert_eq!(receiver.open(&mut buf[..len]), Err(Error::BadRecordMac));
    assert_eq!(buf, good);
    assert_eq!(receiver.sequence_number(), 7);
}

/// Seals `inner` as a `TLSInnerPlaintext` exactly as given, at the
/// sender's next sequence number, bypassing the type byte `seal` appends.
fn seal_raw(sender: &mut RecordCipher, inner: &[u8], buf: &mut [u8]) -> usize {
    let len = HEADER_LEN + inner.len() + TAG_LEN;
    let header = RecordHeader::new(ContentType::ApplicationData, inner.len() + TAG_LEN).unwrap();
    let (head, rest) = buf[..len].split_at_mut(HEADER_LEN);
    head.copy_from_slice(&header.encode());
    let (body, tag_out) = rest.split_at_mut(inner.len());
    body.copy_from_slice(inner);
    let nonce = sender.nonce().unwrap();
    let Engine::Aes128Gcm(k) = &sender.engine else {
        unreachable!()
    };
    tag_out.copy_from_slice(&k.seal(&nonce, head, body).unwrap());
    sender.seq += 1;
    len
}

/// After `bad` is refused with `want`, the receiver is closed: the next
/// record, sealed correctly, is refused too and left untouched. With
/// `short`, `bad` is sent as a bare fragment shorter than a tag.
fn check_closes(bad: &[u8], want: Error, short: bool) {
    let (mut sender, mut receiver) = pair_at(3);
    let mut buf = [0u8; 64];
    let len = if short {
        let header = RecordHeader::new(ContentType::ApplicationData, bad.len()).unwrap();
        buf[..HEADER_LEN].copy_from_slice(&header.encode());
        buf[HEADER_LEN..HEADER_LEN + bad.len()].copy_from_slice(bad);
        sender.seq += 1;
        HEADER_LEN + bad.len()
    } else {
        seal_raw(&mut sender, bad, &mut buf)
    };
    assert_eq!(receiver.open(&mut buf[..len]), Err(want), "{bad:?}");
    assert!(receiver.failed, "{bad:?}");
    assert_eq!(receiver.sequence_number(), 3, "{bad:?}");

    let mut next = [0u8; 64];
    next[HEADER_LEN..HEADER_LEN + 2].copy_from_slice(b"ok");
    let len = sender
        .seal(ContentType::ApplicationData, &mut next, 2, 0)
        .unwrap();
    let sealed = next;
    assert_eq!(receiver.open(&mut next[..len]), Err(Error::BadRecordMac));
    assert_eq!(next, sealed);
}

#[test]
fn a_fragment_shorter_than_a_tag_closes_the_cipher() {
    for n in [0, 1, TAG_LEN - 1] {
        check_closes(&[0xab; TAG_LEN][..n], Error::BadRecordMac, true);
    }
}

#[test]
fn forbidden_decrypted_content_closes_the_cipher() {
    check_closes(&[], Error::MissingContentType, false);
    check_closes(&[0, 0, 0], Error::MissingContentType, false);
    check_closes(&[b'x', 0x14], Error::UnexpectedContentType, false);
    check_closes(&[b'x', 0x30, 0], Error::UnexpectedContentType, false);
    check_closes(&[0x16, 0], Error::EmptyFragment, false);
    check_closes(&[0x15], Error::EmptyFragment, false);
}

#[test]
fn framing_errors_leave_the_cipher_open() {
    let (mut sender, mut receiver) = pair_at(0);
    let mut buf = [0u8; 64];
    buf[HEADER_LEN] = b'y';
    let len = sender
        .seal(ContentType::ApplicationData, &mut buf, 1, 0)
        .unwrap();
    // an incomplete record: the caller has not read all of it yet
    assert_eq!(receiver.open(&mut buf[..len - 1]), Err(Error::DecodeError));
    let mut wrong_outer = buf;
    wrong_outer[0] = 0x16;
    assert_eq!(
        receiver.open(&mut wrong_outer[..len]),
        Err(Error::UnexpectedContentType)
    );
    assert!(!receiver.failed);
    let opened = receiver.open(&mut buf[..len]).unwrap();
    assert_eq!(buf[opened.range()], *b"y");
}

#[test]
fn try_open_skips_a_record_under_another_key_and_stays_open() {
    let (mut sender, mut receiver) = pair_at(5);
    let cpu = CpuFeatures::portable();
    let mut stranger = RecordCipher::aes_128_gcm(&[0x17; 16], &IV, cpu);
    let mut buf = [0u8; 64];
    buf[HEADER_LEN..HEADER_LEN + 3].copy_from_slice(b"0rt");
    let len = stranger
        .seal(ContentType::ApplicationData, &mut buf, 3, 0)
        .unwrap();
    assert_eq!(receiver.try_open(&mut buf[..len]), Ok(None));
    assert_eq!(receiver.sequence_number(), 5);
    assert!(!receiver.failed);
    assert_eq!(buf[HEADER_LEN..len - TAG_LEN], [0; 4]);
    // too short to hold a tag: skipped as well
    let header = RecordHeader::new(ContentType::ApplicationData, 3).unwrap();
    let mut short = [0u8; HEADER_LEN + 3];
    short[..HEADER_LEN].copy_from_slice(&header.encode());
    assert_eq!(receiver.try_open(&mut short), Ok(None));
    assert!(!receiver.failed);

    buf[HEADER_LEN..HEADER_LEN + 2].copy_from_slice(b"ok");
    let len = sender
        .seal(ContentType::ApplicationData, &mut buf, 2, 0)
        .unwrap();
    let opened = receiver.try_open(&mut buf[..len]).unwrap().unwrap();
    assert_eq!(buf[opened.range()], *b"ok");
    assert_eq!(receiver.sequence_number(), 6);
}

#[test]
fn try_open_closes_on_forbidden_content_as_open_does() {
    let (mut sender, mut receiver) = pair_at(0);
    let mut buf = [0u8; 64];
    let len = seal_raw(&mut sender, &[0, 0], &mut buf);
    assert_eq!(
        receiver.try_open(&mut buf[..len]),
        Err(Error::MissingContentType)
    );
    assert!(receiver.failed);
}
