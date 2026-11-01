use torajs_crypto::cpu::CpuFeatures;

use super::{ContentType, HEADER_LEN, RecordCipher};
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
