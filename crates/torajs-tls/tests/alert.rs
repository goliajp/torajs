//! Alert codes (RFC 8446 §6) and the alert each error sends.

use std::collections::HashSet;

use torajs_tls::{Alert, AlertDescription, AlertLevel, Error};

/// Every description RFC 8446 §6 names, with its code.
const NAMED: [(u8, &str); 28] = [
    (0, "close_notify"),
    (10, "unexpected_message"),
    (20, "bad_record_mac"),
    (22, "record_overflow"),
    (40, "handshake_failure"),
    (42, "bad_certificate"),
    (43, "unsupported_certificate"),
    (44, "certificate_revoked"),
    (45, "certificate_expired"),
    (46, "certificate_unknown"),
    (47, "illegal_parameter"),
    (48, "unknown_ca"),
    (49, "access_denied"),
    (50, "decode_error"),
    (51, "decrypt_error"),
    (70, "protocol_version"),
    (71, "insufficient_security"),
    (80, "internal_error"),
    (86, "inappropriate_fallback"),
    (90, "user_canceled"),
    (100, "no_renegotiation"),
    (109, "missing_extension"),
    (110, "unsupported_extension"),
    (112, "unrecognized_name"),
    (113, "bad_certificate_status_response"),
    (115, "unknown_psk_identity"),
    (116, "certificate_required"),
    (120, "no_application_protocol"),
];

#[test]
fn every_code_round_trips() {
    let mut named = 0;
    for code in 0..=u8::MAX {
        let d = AlertDescription::from(code);
        assert_eq!(u8::from(d), code);
        match NAMED.iter().find(|(c, _)| *c == code) {
            Some((_, name)) => {
                assert!(!matches!(d, AlertDescription::Unknown(_)), "{code}");
                assert_eq!(d.to_string(), *name);
                named += 1;
            }
            None => {
                assert!(matches!(d, AlertDescription::Unknown(u) if u.code() == code));
                assert_eq!(d.to_string(), format!("unknown({code})"));
            }
        }
        let level = AlertLevel::from(code);
        assert_eq!(u8::from(level), code);
        assert_eq!(
            matches!(level, AlertLevel::Unknown(_)),
            !(1..=2).contains(&code)
        );
    }
    assert_eq!(named, NAMED.len());
}

#[test]
fn alert_codes_compare_by_code() {
    // every code maps to its own value, so derived equality and hashing
    // are equality and hashing by code
    let descriptions: HashSet<_> = (0..=u8::MAX).map(AlertDescription::from).collect();
    assert_eq!(descriptions.len(), 256);
    let levels: HashSet<_> = (0..=u8::MAX).map(AlertLevel::from).collect();
    assert_eq!(levels.len(), 256);
    for a in 0..=u8::MAX {
        for b in [0, 1, 2, 20, 21, 255] {
            assert_eq!(
                AlertDescription::from(a) == AlertDescription::from(b),
                a == b
            );
            assert_eq!(AlertLevel::from(a) == AlertLevel::from(b), a == b);
        }
    }
    assert_eq!(
        Alert::parse(&[2, 20]).unwrap(),
        Alert::fatal(AlertDescription::BadRecordMac)
    );
}

#[test]
fn named_codes_work_as_match_patterns() {
    const BAD_MAC: AlertDescription = AlertDescription::BadRecordMac;
    const FATAL: AlertLevel = AlertLevel::Fatal;
    let kind = |level: AlertLevel, d: AlertDescription| match (level, d) {
        (FATAL, BAD_MAC) => "fatal mac",
        (_, BAD_MAC) => "mac",
        (_, AlertDescription::Unknown(_)) => "unknown",
        _ => "other",
    };
    assert_eq!(
        kind(AlertLevel::from(2), AlertDescription::from(20)),
        "fatal mac"
    );
    assert_eq!(kind(AlertLevel::from(9), AlertDescription::from(20)), "mac");
    assert_eq!(
        kind(AlertLevel::from(2), AlertDescription::from(21)),
        "unknown"
    );
    assert_eq!(
        kind(AlertLevel::from(2), AlertDescription::from(0)),
        "other"
    );
    // `matches!` and `==` agree on every code
    for code in 0..=u8::MAX {
        let d = AlertDescription::from(code);
        assert_eq!(matches!(d, BAD_MAC), d == BAD_MAC, "{code}");
        assert_eq!(
            matches!(d, AlertDescription::Unknown(_)),
            d.to_string().starts_with("unknown(")
        );
    }
}

#[test]
fn an_alert_is_exactly_two_bytes() {
    let alert = Alert::parse(&[2, 50]).unwrap();
    assert_eq!(alert, Alert::fatal(AlertDescription::DecodeError));
    assert_eq!(alert.encode(), [2, 50]);
    let unknown = Alert::parse(&[9, 200]).unwrap();
    assert!(matches!(unknown.level(), AlertLevel::Unknown(u) if u.code() == 9));
    assert!(matches!(unknown.description(), AlertDescription::Unknown(u) if u.code() == 200));
    assert_eq!(unknown.encode(), [9, 200]);
    for bad in [&[][..], &[2][..], &[2, 0, 1][..], &[1, 0, 1, 0][..]] {
        assert_eq!(Alert::parse(bad), Err(Error::DecodeError), "{bad:?}");
    }
}

#[test]
fn each_error_names_its_alert_and_reason() {
    let table = [
        (Error::DecodeError, Some(50)),
        (Error::UnexpectedContentType, Some(10)),
        (Error::RecordOverflow, Some(22)),
        (Error::BadRecordMac, Some(20)),
        (Error::MissingContentType, Some(10)),
        (Error::EmptyFragment, Some(10)),
        (Error::BadChangeCipherSpec, Some(10)),
        (Error::BadFinished, Some(51)),
        (Error::SequenceExhausted, None),
        (Error::MessageTooLong, Some(80)),
        (Error::BufferTooSmall, Some(80)),
        (Error::HandshakeMessageTooLarge, Some(47)),
        (Error::InvalidServerName, None),
        (Error::InvalidConfig, None),
        (Error::EntropyFailed, None),
    ];
    let mut reasons = Vec::new();
    for (err, code) in table {
        assert_eq!(err.alert().map(u8::from), code, "{err:?}");
        let reason = err.to_string();
        assert!(!reason.is_empty() && !reason.ends_with('.'));
        assert_eq!(reason, reason.to_lowercase());
        reasons.push(reason);
    }
    reasons.sort();
    reasons.dedup();
    assert_eq!(reasons.len(), table.len(), "two errors share a reason");
}

#[test]
fn public_types_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<Alert>();
    check::<AlertDescription>();
    check::<AlertLevel>();
    check::<torajs_tls::UnknownDescription>();
    check::<torajs_tls::UnknownLevel>();
    check::<Error>();
    check::<torajs_tls::codec::Reader<'static>>();
    check::<torajs_tls::codec::Writer<'static>>();
    check::<torajs_tls::record::ContentType>();
    check::<torajs_tls::record::RecordHeader>();
    check::<torajs_tls::record::RecordCipher>();
    check::<torajs_tls::record::Opened>();
}
