//! Every check on the server's encrypted flight, each with the alert RFC
//! 8446 names for it, starting from the messages of RFC 8448 §3.

mod common;
#[path = "common/flight.rs"]
mod flight;

use flight::{
    AcceptAll, NOW, Refuse, extensions, message, refused, server_messages, trace_cert,
    trace_config, trace_flight,
};
use torajs_tls::client::{ClientConfig, Progress, ServerCertVerifier, ServerFlight};
use torajs_tls::{AlertDescription, Error, Rejection, SignatureScheme};

/// Extensions as (type, data) pairs.
type Exts<'a> = &'a [(u16, &'a [u8])];

const EE: u8 = 8;
const CERTIFICATE: u8 = 11;
const CERTIFICATE_REQUEST: u8 = 13;
const CERTIFICATE_VERIFY: u8 = 15;

/// A flight over the trace's own messages, past the first `skip` of them.
fn flight_after<V: ServerCertVerifier>(
    config: ClientConfig<'static>,
    verifier: V,
    skip: usize,
) -> ServerFlight<'static, torajs_crypto::sha2::Sha256, V> {
    let mut flight = trace_flight(config, verifier, NOW);
    for m in &server_messages()[..skip] {
        assert_eq!(flight.read(m), Ok(Progress::More));
    }
    flight
}

#[track_caller]
fn ee_refused(config: ClientConfig<'static>, exts: &[(u16, &[u8])], error: Error) {
    let mut flight = flight_after(config, AcceptAll, 0);
    refused(&mut flight, &message(EE, &extensions(exts)), error);
}

#[track_caller]
fn ee_accepted(config: ClientConfig<'static>, exts: &[(u16, &[u8])]) {
    let mut flight = flight_after(config, AcceptAll, 0);
    assert_eq!(
        flight.read(&message(EE, &extensions(exts))),
        Ok(Progress::More)
    );
}

const ALPN: &[&[u8]] = &[b"h2", b"http/1.1"];

fn alpn_config() -> ClientConfig<'static> {
    trace_config().with_alpn(ALPN).unwrap()
}

#[test]
fn encrypted_extensions_answer_only_what_was_offered() {
    let groups: &[u8] = &[0, 4, 0, 0x1d, 0x01, 0x00];
    ee_accepted(trace_config(), &[]);
    ee_accepted(trace_config(), &[(0, b""), (10, groups), (28, &[0, 64])]);
    ee_accepted(trace_config(), &[(28, &[0xff, 0xff])]);
    ee_accepted(alpn_config(), &[(16, b"\x00\x03\x02h2")]);
    ee_accepted(alpn_config(), &[(16, b"\x00\x09\x08http/1.1")]);

    let unsupported = Error::UnsupportedExtension;
    // server_name without one sent, ALPN without an offer
    let no_name = ClientConfig::new().with_middlebox_compatibility(false);
    ee_refused(no_name, &[(0, b"")], unsupported);
    ee_refused(trace_config(), &[(16, b"\x00\x03\x02h2")], unsupported);
    // never sent: max_fragment_length, early_data, pre_shared_key, and an
    // unknown type
    for ty in [1, 41, 42, 0xff01, 0xfe0d] {
        ee_refused(trace_config(), &[(ty, b"")], unsupported);
    }
    assert_eq!(
        unsupported.alert(),
        Some(AlertDescription::UnsupportedExtension)
    );
}

#[test]
fn encrypted_extensions_refuse_illegal_values() {
    let illegal = Error::IllegalParameter;
    // defined for other messages (§4.2)
    for ty in [43, 51, 13, 44] {
        ee_refused(trace_config(), &[(ty, &[0, 2, 3, 4])], illegal);
    }
    // listed twice
    let groups: &[u8] = &[0, 2, 0, 0x1d];
    ee_refused(trace_config(), &[(10, groups), (10, groups)], illegal);
    ee_refused(trace_config(), &[(0, b""), (0, b"")], illegal);
    // ALPN: a protocol not offered, two protocols
    ee_refused(alpn_config(), &[(16, b"\x00\x03\x02h3")], illegal);
    ee_refused(alpn_config(), &[(16, b"\x00\x06\x02h2\x02h2")], illegal);
    // record_size_limit below 64 (RFC 8449 §4)
    ee_refused(trace_config(), &[(28, &[0, 63])], illegal);
    assert_eq!(illegal.alert(), Some(AlertDescription::IllegalParameter));
}

#[test]
fn malformed_encrypted_extensions_are_decode_errors() {
    let decode = Error::DecodeError;
    ee_refused(trace_config(), &[(0, b"x")], decode);
    for groups in [&[0, 0][..], &[0, 1, 0x1d], &[0, 2, 0], &[0, 3, 0, 0x1d, 0]] {
        ee_refused(trace_config(), &[(10, groups)], decode);
    }
    for alpn in [
        &b"\x00\x01\x00"[..],
        b"\x00\x03\x02h2\x00",
        b"\x00\x04\x03h2",
    ] {
        ee_refused(alpn_config(), &[(16, alpn)], decode);
    }
    ee_refused(trace_config(), &[(28, &[0x40])], decode);
    ee_refused(trace_config(), &[(28, &[0x40, 0, 1])], decode);
    // the block and the body must fill their lengths
    let mut flight = flight_after(trace_config(), AcceptAll, 0);
    refused(&mut flight, &message(EE, &[0, 0, 0]), decode);
    let mut flight = flight_after(trace_config(), AcceptAll, 0);
    refused(&mut flight, &message(EE, &[0, 4, 0, 0]), decode);
}

#[test]
fn messages_must_come_in_order() {
    let messages = server_messages();
    for (skip, wrong) in [
        (0, 1),
        (0, 3),
        (1, 0),
        (1, 2),
        (1, 3),
        (2, 1),
        (2, 3),
        (3, 2),
    ] {
        let mut flight = flight_after(trace_config(), AcceptAll, skip);
        refused(&mut flight, &messages[wrong], Error::UnexpectedMessage);
    }
    // a CertificateRequest only right after EncryptedExtensions
    let request = message(CERTIFICATE_REQUEST, &request_body(&[(13, &[0, 2, 8, 4])]));
    for skip in [0, 2, 3] {
        let mut flight = flight_after(trace_config(), AcceptAll, skip);
        refused(&mut flight, &request, Error::UnexpectedMessage);
    }
    // and only once
    let mut flight = flight_after(trace_config(), AcceptAll, 1);
    assert_eq!(flight.read(&request), Ok(Progress::More));
    refused(&mut flight, &request, Error::UnexpectedMessage);
}

/// An empty `certificate_request_context`, then the extensions.
fn request_body(exts: &[(u16, &[u8])]) -> Vec<u8> {
    let mut body = vec![0];
    body.extend_from_slice(&extensions(exts));
    body
}

#[test]
fn a_certificate_request_is_checked_and_joins_the_transcript() {
    let schemes: &[u8] = &[0, 2, 8, 4];
    // unknown extensions are ignored (§4.3.2), certificate_authorities too
    let request = request_body(&[(47, b"\x00\x00"), (13, schemes), (0xfe0d, b"x")]);
    let mut flight = flight_after(trace_config(), AcceptAll, 1);
    assert_eq!(
        flight.read(&message(CERTIFICATE_REQUEST, &request)),
        Ok(Progress::More)
    );
    // the empty Certificate, then Finished
    assert_eq!(flight.client_flight_len(), 8 + 36);
    let messages = server_messages();
    assert_eq!(flight.read(&messages[1]), Ok(Progress::More));
    // the server signed a transcript without the request
    refused(&mut flight, &messages[2], Error::BadSignature);

    let cases: [(Exts<'_>, Error); 7] = [
        (&[], Error::MissingExtension),
        (&[(47, b"")], Error::MissingExtension),
        // listed twice: decode_error, as the server answers a ClientHello
        (&[(13, schemes), (13, schemes)], Error::DecodeError),
        (&[(47, b""), (13, schemes), (47, b"")], Error::DecodeError),
        (&[(13, schemes), (51, b"")], Error::IllegalParameter),
        (&[(13, &[0, 0])], Error::DecodeError),
        (&[(13, &[0, 3, 8, 4, 0])], Error::DecodeError),
    ];
    for (exts, error) in cases {
        let mut flight = flight_after(trace_config(), AcceptAll, 1);
        refused(
            &mut flight,
            &message(CERTIFICATE_REQUEST, &request_body(exts)),
            error,
        );
    }
    assert_eq!(
        Error::MissingExtension.alert(),
        Some(AlertDescription::MissingExtension)
    );

    // a context belongs to post-handshake authentication (§4.3.2)
    let mut with_context = vec![2, b'a', b'b'];
    with_context.extend_from_slice(&extensions(&[(13, schemes)]));
    let mut flight = flight_after(trace_config(), AcceptAll, 1);
    refused(
        &mut flight,
        &message(CERTIFICATE_REQUEST, &with_context),
        Error::DecodeError,
    );
    assert_eq!(
        Error::DecodeError.alert(),
        Some(AlertDescription::DecodeError)
    );
}

/// A `Certificate` with the given context and entries (data, extensions).
fn certificate(context: &[u8], entries: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut list = Vec::new();
    for (data, exts) in entries {
        list.extend_from_slice(&(data.len() as u32).to_be_bytes()[1..]);
        list.extend_from_slice(data);
        list.extend_from_slice(&(exts.len() as u16).to_be_bytes());
        list.extend_from_slice(exts);
    }
    let mut body = vec![context.len() as u8];
    body.extend_from_slice(context);
    body.extend_from_slice(&(list.len() as u32).to_be_bytes()[1..]);
    body.extend_from_slice(&list);
    message(CERTIFICATE, &body)
}

#[track_caller]
fn certificate_refused<V: ServerCertVerifier>(
    config: ClientConfig<'static>,
    verifier: V,
    message: &[u8],
    error: Error,
) {
    let mut flight = flight_after(config, verifier, 1);
    refused(&mut flight, message, error);
}

#[test]
fn the_certificate_message_is_checked() {
    let cert = trace_cert();
    let ok = certificate(b"", &[(&cert, b"")]);
    assert_eq!(ok, server_messages()[1]);
    let config = trace_config;
    certificate_refused(
        config(),
        AcceptAll,
        &certificate(b"x", &[(&cert, b"")]),
        Error::IllegalParameter,
    );
    certificate_refused(
        config(),
        AcceptAll,
        &certificate(b"", &[]),
        Error::DecodeError,
    );
    certificate_refused(
        config(),
        AcceptAll,
        &certificate(b"", &[(&cert, b""), (b"", b"")]),
        Error::DecodeError,
    );
    // status_request in an entry: the client asked for no extension
    let entry_exts: &[u8] = &[0, 5, 0, 0];
    certificate_refused(
        config(),
        AcceptAll,
        &certificate(b"", &[(&cert, entry_exts)]),
        Error::UnsupportedExtension,
    );

    // up to MAX_INTERMEDIATES other certificates, then no more
    let max = torajs_tls::client::MAX_INTERMEDIATES;
    let mut entries: Vec<(&[u8], &[u8])> = vec![(&cert, b"")];
    entries.extend(std::iter::repeat_n((&b"other"[..], &b""[..]), max));
    let mut flight = flight_after(config(), AcceptAll, 1);
    assert_eq!(flight.read(&certificate(b"", &entries)), Ok(Progress::More));
    entries.push((b"one more", b""));
    certificate_refused(
        config(),
        AcceptAll,
        &certificate(b"", &entries),
        Error::UnsupportedCertificate,
    );
}

#[test]
fn the_end_entity_must_parse_suit_tls_and_satisfy_the_verifier() {
    let cert = trace_cert();
    let ok = certificate(b"", &[(&cert, b"")]);
    let x = torajs_x509::Error::BadDer;
    certificate_refused(
        trace_config(),
        AcceptAll,
        &certificate(b"", &[(b"\x30\x00", b"")]),
        Error::Certificate(x),
    );
    // the trace's key has 1024 bits
    let strict = trace_config().with_min_rsa_bits(1025);
    certificate_refused(strict, AcceptAll, &ok, Error::UnsupportedCertificate);
    let mut flight = flight_after(trace_config().with_min_rsa_bits(1024), AcceptAll, 1);
    assert_eq!(flight.read(&ok), Ok(Progress::More));
    for error in [
        torajs_x509::Error::UnknownIssuer,
        torajs_x509::Error::CertExpired,
    ] {
        certificate_refused(
            trace_config(),
            Refuse(error.into()),
            &ok,
            Error::Certificate(error),
        );
    }
}

#[test]
fn verifier_names_the_alert() {
    let ok = certificate(b"", &[(&trace_cert(), b"")]);
    let denied = Rejection::with_alert(AlertDescription::AccessDenied).unwrap();
    let error = Error::CertificateRejected(AlertDescription::AccessDenied);
    certificate_refused(trace_config(), Refuse(denied), &ok, error);
    assert_eq!(error.alert(), Some(AlertDescription::AccessDenied));
    assert_eq!(Error::from(denied), error);
}

#[test]
fn the_certificate_verify_is_checked() {
    let cv = &server_messages()[2];
    // rsa_pss_rsae_sha256 over a 128-byte signature
    assert_eq!(cv[4..8], [0x08, 0x04, 0x00, 0x80]);
    let with_scheme = |code: [u8; 2]| {
        let mut m = cv.clone();
        m[4..6].copy_from_slice(&code);
        m
    };
    // PKCS #1 v1.5, ECDSA with an RSA key, rsa_pkcs1_sha1, rsa_pss_pss_sha256
    for code in [[4, 1], [4, 3], [2, 1], [8, 9]] {
        let mut flight = flight_after(trace_config(), AcceptAll, 2);
        refused(&mut flight, &with_scheme(code), Error::IllegalParameter);
    }
    // the right scheme, not offered
    let no_pss = trace_config()
        .with_signature_schemes(&[SignatureScheme::RsaPssRsaeSha384])
        .unwrap();
    let mut flight = flight_after(no_pss, AcceptAll, 2);
    refused(&mut flight, cv, Error::IllegalParameter);

    for at in [8, 70, cv.len() - 1] {
        let mut bad = cv.clone();
        bad[at] ^= 0x80;
        let mut flight = flight_after(trace_config(), AcceptAll, 2);
        refused(&mut flight, &bad, Error::BadSignature);
    }
    let mut short = message(CERTIFICATE_VERIFY, &cv[4..cv.len() - 1]);
    short[7] = 0x7f;
    let mut flight = flight_after(trace_config(), AcceptAll, 2);
    refused(&mut flight, &short, Error::BadSignature);
    assert_eq!(
        Error::BadSignature.alert(),
        Some(AlertDescription::DecryptError)
    );
}

#[test]
fn the_server_finished_is_checked() {
    let finished = &server_messages()[3];
    let mut flight = flight_after(trace_config(), AcceptAll, 3);
    let mut bad = finished.clone();
    bad[4] ^= 1;
    refused(&mut flight, &bad, Error::BadFinished);
    // verify_data one byte short, or one too long: a message of the wrong
    // length (§6)
    let short = message(20, &finished[4..35]);
    let long = message(20, &[&finished[4..], &[0]].concat());
    for m in [short, long] {
        let mut flight = flight_after(trace_config(), AcceptAll, 3);
        refused(&mut flight, &m, Error::DecodeError);
    }
    assert_eq!(
        Error::BadFinished.alert(),
        Some(AlertDescription::DecryptError)
    );
}
