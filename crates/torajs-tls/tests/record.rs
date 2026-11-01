//! Record framing and protection: limits, tampering, and the content-type
//! rules of RFC 8446 §5.

use torajs_crypto::Aead;
use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::gcm::Aes128Gcm;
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
        // every byte of the version, the fragment and the tag is authenticated
        let positions = (1..3).chain(HEADER_LEN..record.len());
        for i in positions {
            let mut rx = pairs().into_iter().find(|p| p.0 == name).unwrap().2;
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

/// Seals `inner` as a `TLSInnerPlaintext` exactly as given, bypassing the
/// content-type byte `RecordCipher::seal` appends.
fn raw_record(inner: &[u8]) -> Vec<u8> {
    let key = Aes128Gcm::new(&KEY16, CpuFeatures::portable());
    let len = (inner.len() + 16) as u16;
    let mut rec = vec![0x17, 0x03, 0x03];
    rec.extend_from_slice(&len.to_be_bytes());
    let aad: [u8; 5] = rec[..].try_into().unwrap();
    let mut body = inner.to_vec();
    let tag = key.seal(&IV, &aad, &mut body).unwrap();
    rec.extend_from_slice(&body);
    rec.extend_from_slice(&tag);
    rec
}

fn open_raw(inner: &[u8]) -> Result<ContentType, Error> {
    let mut rx = RecordCipher::aes_128_gcm(&KEY16, &IV, CpuFeatures::portable());
    rx.open(&mut raw_record(inner)).map(|o| o.content_type())
}

#[test]
fn inner_content_type_rules() {
    assert_eq!(open_raw(&[0x17, 0, 0]), Ok(ContentType::ApplicationData));
    // no non-zero byte: no content type (§5.4)
    for inner in [&[][..], &[0][..], &[0; 40][..]] {
        assert_eq!(open_raw(inner), Err(Error::MissingContentType));
    }
    // a protected change_cipher_spec, or an unknown type (§5)
    assert_eq!(open_raw(&[1, 0x14]), Err(Error::UnexpectedContentType));
    assert_eq!(open_raw(&[1, 0x18, 0]), Err(Error::UnexpectedContentType));
    // an empty handshake fragment, padded or not (§5.1)
    assert_eq!(open_raw(&[0x16]), Err(Error::EmptyHandshakeFragment));
    assert_eq!(open_raw(&[0x16, 0, 0]), Err(Error::EmptyHandshakeFragment));
    for e in [
        Error::MissingContentType,
        Error::UnexpectedContentType,
        Error::EmptyHandshakeFragment,
    ] {
        assert_eq!(e.alert(), Some(AlertDescription::UnexpectedMessage));
    }
}

#[test]
fn outer_framing_rules() {
    let mut rx = RecordCipher::aes_128_gcm(&KEY16, &IV, CpuFeatures::portable());
    let good = raw_record(&[b'x', 0x17]);
    // the outer type of a protected record is application_data (§5.2)
    let mut bad = good.clone();
    bad[0] = 0x16;
    assert_eq!(rx.open(&mut bad), Err(Error::UnexpectedContentType));
    // a record shorter than its header says
    let mut short = good.clone();
    assert_eq!(
        rx.open(&mut short[..good.len() - 1]),
        Err(Error::DecodeError)
    );
    assert_eq!(rx.open(&mut short[..3]), Err(Error::DecodeError));
    // bytes after the record are left alone
    let mut long = good.clone();
    long.extend_from_slice(b"next");
    let opened = rx.open(&mut long).unwrap();
    assert_eq!(long[opened.range()], *b"x");
    assert_eq!(long[good.len()..], *b"next");

    assert_eq!(
        RecordHeader::parse(&[0x18, 3, 3, 0, 1]),
        Err(Error::UnexpectedContentType)
    );
    assert_eq!(
        RecordHeader::parse(&[0x00, 3, 3, 0, 1]),
        Err(Error::UnexpectedContentType)
    );
    let empty_hs = RecordHeader::parse(&[0x16, 3, 3, 0, 0]).unwrap();
    assert_eq!(
        empty_hs.check_plaintext(),
        Err(Error::EmptyHandshakeFragment)
    );
    let empty_ccs = RecordHeader::parse(&[0x14, 3, 3, 0, 0]).unwrap();
    assert_eq!(empty_ccs.check_plaintext(), Ok(()));
    // the legacy version is not checked (§5.1)
    let odd = RecordHeader::parse(&[0x15, 0xfe, 0xfd, 0, 2]).unwrap();
    assert_eq!(odd.legacy_version(), 0xfefd);
}
