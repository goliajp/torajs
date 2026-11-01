//! Record framing and protection: limits, tampering and padding.

use torajs_crypto::cpu::CpuFeatures;
use torajs_tls::record::{
    ContentType, HEADER_LEN, MAX_CIPHERTEXT_LEN, MAX_PLAINTEXT_LEN, RecordCipher, RecordHeader,
};
use torajs_tls::{AlertDescription, Error, MIN_BUFFER_LEN};

const KEY16: [u8; 16] = [0x0f; 16];
const KEY32: [u8; 32] = [0x1e; 32];
const IV: [u8; 12] = [0x2d; 12];

/// A sender and a receiver for each AEAD, on both code paths.
fn pairs() -> Vec<(&'static str, RecordCipher, RecordCipher)> {
    let mut out = Vec::new();
    for cpu in [CpuFeatures::portable(), CpuFeatures::compile_time()] {
        let make = |which| match which {
            0 => RecordCipher::aes_128_gcm(&KEY16, &IV, cpu),
            1 => RecordCipher::aes_256_gcm(&KEY32, &IV, cpu),
            _ => RecordCipher::chacha20_poly1305(&KEY32, &IV, cpu),
        };
        for (which, name) in ["aes-128-gcm", "aes-256-gcm", "chacha20-poly1305"]
            .into_iter()
            .enumerate()
        {
            out.push((name, make(which), make(which)));
        }
    }
    out
}

fn sealed(c: &mut RecordCipher, content_type: ContentType, content: &[u8], pad: usize) -> Vec<u8> {
    let mut buf = vec![0; MIN_BUFFER_LEN];
    buf[HEADER_LEN..HEADER_LEN + content.len()].copy_from_slice(content);
    let len = c.seal(content_type, &mut buf, content.len(), pad).unwrap();
    buf.truncate(len);
    buf
}

#[test]
fn every_flipped_bit_position_fails_authentication() {
    for (name, mut tx, _) in pairs() {
        let record = sealed(&mut tx, ContentType::ApplicationData, b"attack at dawn", 3);
        assert_eq!(record.len() % 2, 1, "the low length bit flips upwards");
        let receiver = || pairs().into_iter().find(|p| p.0 == name).unwrap().2;
        // every byte of the version, the fragment and the tag is authenticated
        let positions = (1..3).chain(HEADER_LEN..record.len());
        for i in positions {
            let mut rx = receiver();
            let mut bad = record.clone();
            bad[i] ^= 0x01;
            assert_eq!(
                rx.open(&mut bad),
                Err(Error::BadRecordMac),
                "{name} byte {i}"
            );
            let encrypted = &bad[HEADER_LEN..bad.len() - 16];
            assert!(encrypted.iter().all(|&b| b == 0), "{name}: plaintext left");
        }
        // the type and the length are checked before decryption: a flip in
        // them turns the outer type into handshake, or the length past the
        // end of the record
        for (i, want) in [
            (0, Error::UnexpectedContentType),
            (3, Error::DecodeError),
            (4, Error::DecodeError),
        ] {
            let mut bad = record.clone();
            bad[i] ^= 0x01;
            assert_eq!(receiver().open(&mut bad), Err(want), "{name} byte {i}");
            assert_eq!(bad[HEADER_LEN..], record[HEADER_LEN..], "{name} byte {i}");
        }
    }
    assert_eq!(
        Error::BadRecordMac.alert(),
        Some(AlertDescription::BadRecordMac)
    );
}

#[test]
fn padding_is_stripped_and_content_types_survive() {
    for (name, mut tx, mut rx) in pairs() {
        for (content_type, pad) in [
            (ContentType::Handshake, 0),
            (ContentType::Alert, 1),
            (ContentType::ApplicationData, 200),
        ] {
            let mut record = sealed(&mut tx, content_type, b"\x00\x01\x00", pad);
            assert_eq!(record.len(), HEADER_LEN + 3 + 1 + pad + 16, "{name}");
            let opened = rx.open(&mut record).unwrap();
            assert_eq!(opened.content_type(), content_type, "{name}");
            assert_eq!(record[opened.range()], *b"\x00\x01\x00", "{name}");
        }
        // zero-length application data is allowed (§5.1)
        let mut record = sealed(&mut tx, ContentType::ApplicationData, b"", 5);
        assert!(rx.open(&mut record).unwrap().range().is_empty());
    }
}

#[test]
fn record_length_limits() {
    let header = |len: u16| {
        let [hi, lo] = len.to_be_bytes();
        [0x17, 0x03, 0x03, hi, lo]
    };
    assert_eq!(MAX_CIPHERTEXT_LEN, 16_640);
    assert!(RecordHeader::parse(&header(16_640)).is_ok());
    assert_eq!(
        RecordHeader::parse(&header(16_641)),
        Err(Error::RecordOverflow)
    );
    assert_eq!(
        RecordHeader::parse(&header(u16::MAX)),
        Err(Error::RecordOverflow)
    );
    assert_eq!(
        Error::RecordOverflow.alert(),
        Some(AlertDescription::RecordOverflow)
    );

    let plain = |len| RecordHeader::new(ContentType::Handshake, len).unwrap();
    assert_eq!(plain(16_384).check_plaintext(), Ok(()));
    assert_eq!(plain(16_385).check_plaintext(), Err(Error::RecordOverflow));
    assert_eq!(
        RecordHeader::new(ContentType::Alert, 16_641),
        Err(Error::MessageTooLong)
    );

    // a protected record whose inner plaintext would exceed 2^14 + 1 bytes
    for (name, _, mut rx) in pairs() {
        for (fragment_len, want) in [
            (16_641, Error::RecordOverflow),
            (16_640, Error::RecordOverflow),
            (MAX_PLAINTEXT_LEN + 2 + 16, Error::RecordOverflow),
            (MAX_PLAINTEXT_LEN + 1 + 16, Error::BadRecordMac),
            (15, Error::BadRecordMac),
        ] {
            let mut rec = vec![0; HEADER_LEN + fragment_len];
            rec[..HEADER_LEN].copy_from_slice(&header(fragment_len as u16));
            assert_eq!(rx.open(&mut rec), Err(want), "{name} {fragment_len}");
            assert_eq!(rx.sequence_number(), 0);
        }
    }
}

#[test]
fn sealing_respects_lengths_and_buffers() {
    for (name, mut tx, mut rx) in pairs() {
        let mut buf = vec![0; MIN_BUFFER_LEN];
        let full = tx.seal(
            ContentType::ApplicationData,
            &mut buf,
            MAX_PLAINTEXT_LEN - 9,
            9,
        );
        assert_eq!(full, Ok(HEADER_LEN + MAX_PLAINTEXT_LEN + 1 + 16), "{name}");
        rx.open(&mut buf[..full.unwrap()]).unwrap();
        assert_eq!(
            tx.seal(ContentType::ApplicationData, &mut buf, MAX_PLAINTEXT_LEN, 1),
            Err(Error::MessageTooLong)
        );
        assert_eq!(
            tx.seal(ContentType::ApplicationData, &mut buf, 1, usize::MAX),
            Err(Error::MessageTooLong)
        );
        let mut small = [0u8; HEADER_LEN + 4 + 16];
        assert_eq!(
            tx.seal(ContentType::Alert, &mut small, 4, 0),
            Err(Error::BufferTooSmall)
        );
        assert_eq!(
            tx.sequence_number(),
            1,
            "{name}: refused seals used no number"
        );
    }
    assert_eq!(
        Error::BufferTooSmall.alert(),
        Some(AlertDescription::InternalError)
    );
}
