//! Alert codes (RFC 8446 §6) and the alert each error sends.

use std::collections::HashSet;

use torajs_tls::{Alert, AlertDescription, AlertLevel, Error};

/// Every description RFC 8446 §6 names, with its code.
const NAMED: [(u8, &str); 27] = [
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
                assert!(matches!(d, AlertDescription::Unknown(c) if c == code));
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
    let mut set = HashSet::new();
    for code in 0..=u8::MAX {
        let unknown = AlertDescription::Unknown(code);
        assert_eq!(unknown, AlertDescription::from(code));
        assert!(set.insert(AlertDescription::from(code)));
        // the same code hashes alike whichever variant carries it
        assert!(!set.insert(unknown), "{code}");
        assert_eq!(AlertLevel::Unknown(code), AlertLevel::from(code));
    }
    assert_eq!(
        AlertDescription::Unknown(20),
        AlertDescription::BadRecordMac
    );
    assert_ne!(
        AlertDescription::Unknown(21),
        AlertDescription::BadRecordMac
    );
    let levels: HashSet<_> = [AlertLevel::Unknown(2), AlertLevel::Fatal].into();
    assert_eq!(levels.len(), 1);
    assert_eq!(
        Alert::new(AlertLevel::Unknown(2), AlertDescription::Unknown(20)),
        Alert::fatal(AlertDescription::BadRecordMac)
    );
}

#[test]
fn an_alert_is_exactly_two_bytes() {
    let alert = Alert::parse(&[2, 50]).unwrap();
    assert_eq!(alert, Alert::fatal(AlertDescription::DecodeError));
    assert_eq!(alert.encode(), [2, 50]);
    let unknown = Alert::parse(&[9, 200]).unwrap();
    assert_eq!(unknown.level(), AlertLevel::Unknown(9));
    assert_eq!(unknown.description(), AlertDescription::Unknown(200));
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
        (Error::SequenceExhausted, None),
        (Error::MessageTooLong, Some(80)),
        (Error::BufferTooSmall, Some(80)),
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
    check::<Error>();
    check::<torajs_tls::codec::Reader<'static>>();
    check::<torajs_tls::codec::Writer<'static>>();
    check::<torajs_tls::record::ContentType>();
    check::<torajs_tls::record::RecordHeader>();
    check::<torajs_tls::record::RecordCipher>();
    check::<torajs_tls::record::Opened>();
}
