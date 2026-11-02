//! The content-type rules of RFC 8446 §5 and §5.1, on both sides of a
//! protected record and on unprotected record headers.

use torajs_crypto::Aead;
use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::gcm::Aes128Gcm;
use torajs_tls::record::{
    ContentType, HEADER_LEN, MAX_CIPHERTEXT_LEN, MAX_PLAINTEXT_LEN, RecordCipher, RecordHeader,
};
use torajs_tls::{AlertDescription, Error, MIN_BUFFER_LEN};

const KEY: [u8; 16] = [0x0f; 16];
const IV: [u8; 12] = [0x2d; 12];

fn cipher() -> RecordCipher {
    RecordCipher::aes_128_gcm(&KEY, &IV, CpuFeatures::portable())
}

/// Seals `inner` as a `TLSInnerPlaintext` exactly as given, bypassing the
/// content-type byte `RecordCipher::seal` appends.
fn raw_record(inner: &[u8]) -> Vec<u8> {
    let key = Aes128Gcm::new(&KEY, CpuFeatures::portable());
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
    cipher()
        .open(&mut raw_record(inner))
        .map(|o| o.content_type())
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
    // an empty change_cipher_spec is refused for its type first
    assert_eq!(open_raw(&[0x14]), Err(Error::UnexpectedContentType));
    // an empty handshake or alert fragment, padded or not (§5.1)
    for inner in [&[0x16][..], &[0x16, 0, 0][..], &[0x15][..], &[0x15, 0][..]] {
        assert_eq!(open_raw(inner), Err(Error::EmptyFragment), "{inner:?}");
    }
    // zero-length application data is allowed (§5.1)
    assert_eq!(open_raw(&[0x17, 0]), Ok(ContentType::ApplicationData));
    for e in [
        Error::MissingContentType,
        Error::UnexpectedContentType,
        Error::EmptyFragment,
    ] {
        assert_eq!(e.alert(), Some(AlertDescription::UnexpectedMessage));
    }
}

#[test]
fn every_inner_type_byte_is_accepted_exactly_when_tls13_defines_it() {
    let mut accepted = Vec::new();
    for b in 0..=u8::MAX {
        match open_raw(&[1, b]) {
            Ok(t) => {
                assert_eq!(u8::from(t), b);
                accepted.push(b);
            }
            // for b == 0 the type byte is the leading 1, which is unknown too
            Err(e) => assert_eq!(e, Error::UnexpectedContentType, "{b}"),
        }
    }
    // alert, handshake, application_data; never change_cipher_spec (§5)
    assert_eq!(accepted, [21, 22, 23]);
}

#[test]
fn every_outer_type_byte_parses_exactly_when_tls13_defines_it() {
    let parsed: Vec<u8> = (0..=u8::MAX)
        .filter(|&b| match RecordHeader::parse(&[b, 3, 3, 0, 1]) {
            Ok(h) => u8::from(h.content_type()) == b,
            Err(e) => {
                assert_eq!(e, Error::UnexpectedContentType, "{b}");
                false
            }
        })
        .collect();
    assert_eq!(parsed, [20, 21, 22, 23]);
}

#[test]
fn seal_refuses_change_cipher_spec_and_empty_non_application_content() {
    let mut tx = cipher();
    let mut buf = vec![0xee; MIN_BUFFER_LEN];
    let before = buf.clone();
    for (content_type, len, want) in [
        (
            ContentType::ChangeCipherSpec,
            1,
            Error::UnexpectedContentType,
        ),
        (
            ContentType::ChangeCipherSpec,
            0,
            Error::UnexpectedContentType,
        ),
        (ContentType::Handshake, 0, Error::EmptyFragment),
        (ContentType::Alert, 0, Error::EmptyFragment),
    ] {
        for pad in [0, 7] {
            let got = tx.seal(content_type, &mut buf, len, pad);
            assert_eq!(got, Err(want), "{content_type:?} {len} {pad}");
        }
    }
    assert_eq!(buf, before, "a refused seal writes nothing");
    assert_eq!(tx.sequence_number(), 0, "a refused seal uses no number");
    let len = tx.seal(ContentType::ApplicationData, &mut buf, 0, 0);
    assert_eq!(len, Ok(HEADER_LEN + 1 + 16));
}

#[test]
fn empty_alert_and_change_cipher_spec_fragments_are_rejected() {
    for (head, want) in [
        ([0x14, 3, 3, 0, 0], Err(Error::BadChangeCipherSpec)),
        ([0x15, 3, 3, 0, 0], Err(Error::EmptyFragment)),
        ([0x16, 3, 3, 0, 0], Err(Error::EmptyFragment)),
        ([0x17, 3, 3, 0, 0], Ok(())),
        ([0x14, 3, 3, 0, 1], Ok(())),
    ] {
        let header = RecordHeader::parse(&head).unwrap();
        assert_eq!(header.check_plaintext(), want, "{head:?}");
    }
}

#[test]
fn a_plaintext_change_cipher_spec_is_one_byte_long() {
    for len in 0..=u16::MAX {
        let [l0, l1] = len.to_be_bytes();
        let Ok(header) = RecordHeader::parse(&[0x14, 3, 3, l0, l1]) else {
            assert!(usize::from(len) > MAX_CIPHERTEXT_LEN);
            continue;
        };
        let want = match usize::from(len) {
            1 => Ok(()),
            n if n > MAX_PLAINTEXT_LEN => Err(Error::RecordOverflow),
            _ => Err(Error::BadChangeCipherSpec),
        };
        assert_eq!(header.check_plaintext(), want, "{len}");
    }
    assert_eq!(
        Error::BadChangeCipherSpec.alert(),
        Some(AlertDescription::UnexpectedMessage)
    );
}

#[test]
fn outer_framing_rules() {
    let mut rx = cipher();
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
    // the legacy version is not checked (§5.1)
    let odd = RecordHeader::parse(&[0x15, 0xfe, 0xfd, 0, 2]).unwrap();
    assert_eq!(odd.legacy_version(), 0xfefd);
}

/// A record refused for its decrypted content leaves no plaintext in the
/// caller's buffer, as a record that fails authentication does.
#[test]
fn refused_content_is_wiped_like_a_failed_tag() {
    let secret = [0x5a, 0x5a, 0x5a];
    let cases: [(Vec<u8>, Error); 3] = [
        (
            [&secret[..], &[0x14]].concat(),
            Error::UnexpectedContentType,
        ),
        (
            [&secret[..], &[0x99, 0]].concat(),
            Error::UnexpectedContentType,
        ),
        (vec![0x16, 0, 0], Error::EmptyFragment),
    ];
    for (inner, err) in cases {
        let mut rec = raw_record(&inner);
        let len = rec.len();
        assert_eq!(cipher().open(&mut rec).unwrap_err(), err);
        assert!(
            rec[HEADER_LEN..len - 16].iter().all(|&b| b == 0),
            "{inner:?}"
        );
    }
    // the same bytes in an accepted record stay in place
    let mut rec = raw_record(&[0x5a, 0x5a, 0x5a, 0x17]);
    let opened = cipher().open(&mut rec).unwrap();
    assert_eq!(rec[opened.range()], secret);
}
