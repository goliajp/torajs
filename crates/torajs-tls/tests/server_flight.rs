//! The server's encrypted flight of RFC 8448 §3, decrypted, checked and
//! answered byte for byte, and the outcome of the handshake.

// the trace data is shared with other test crates; this one uses part of it
#![allow(dead_code)]

mod common;
#[path = "common/flight.rs"]
mod flight;

use std::cell::RefCell;

use common::{hex, hex_array};
use flight::{AcceptAll, NOW, server_messages, trace_cert, trace_config, trace_flight};
use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::sha2::{Sha256, Sha384};
use torajs_tls::client::{
    ClientConfig, Progress, ServerCertVerifier, ServerCheck, ServerFlight, ServerHelloMessage,
};
use torajs_tls::codec::split_handshake_message;
use torajs_tls::key_schedule::{Suite, Transcript};
use torajs_tls::record::{ContentType, HEADER_LEN};
use torajs_tls::{AlertDescription, CipherSuite, Error, MIN_BUFFER_LEN};
use torajs_x509::{Cert, ServerName, TrustAnchor, UnixTime, Verifier};

include!("data/rfc8448_s3.rs");
include!("data/rfc8448_s3_keys.rs");

/// Trusts the trace's certificate alone, and records what it was asked.
struct TrustTrace {
    der: Vec<u8>,
    calls: RefCell<Vec<(String, u64, usize)>>,
}

impl ServerCertVerifier for TrustTrace {
    fn verify_server_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        server_name: &ServerName<'_>,
        now: UnixTime,
    ) -> Result<(), torajs_tls::Rejection> {
        let name = format!("{server_name:?}");
        let call = (name, now.as_secs(), intermediates.len());
        self.calls.borrow_mut().push(call);
        if end_entity.tbs() == Cert::parse(&self.der)?.tbs() {
            Ok(())
        } else {
            Err(torajs_x509::Error::UnknownIssuer.into())
        }
    }
}

fn trust_trace() -> TrustTrace {
    TrustTrace {
        der: trace_cert(),
        calls: RefCell::new(Vec::new()),
    }
}

#[test]
fn rfc8448_server_flight_and_client_finished() {
    let verifier = trust_trace();
    let mut flight = trace_flight(trace_config(), &verifier, NOW);

    // the server's handshake record, opened under the flight's key
    let mut record = hex(SERVER_HS_RECORD);
    let server_key = flight.server_traffic_key();
    assert_eq!(server_key.key(), hex(SERVER_HS_KEY));
    let mut rx = server_key.record_cipher(CpuFeatures::compile_time());
    let opened = rx.open(&mut record).unwrap();
    assert_eq!(opened.content_type(), ContentType::Handshake);
    assert_eq!(record[opened.range()], hex(SERVER_HS_PAYLOAD));

    // its four messages, read in order; the Finished ends the record
    let mut rest = &record[opened.range()];
    let mut progress = Vec::new();
    while let Some((message, tail)) = split_handshake_message(rest) {
        progress.push(flight.read(message).unwrap());
        rest = tail;
    }
    assert!(rest.is_empty());
    let more = Progress::More;
    assert_eq!(progress, [more, more, more, Progress::Complete]);
    let calls = verifier.calls.borrow().clone();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].0.contains("\"server\""), "{calls:?}");
    assert_eq!((calls[0].1, calls[0].2), (NOW.as_secs(), 0));

    // the client's Finished, as the trace sends it
    let mut out = [0u8; 64];
    assert_eq!(flight.client_flight_len(), 36);
    let done = flight.finish(&mut out).unwrap();
    assert_eq!(out[..done.written_len()], hex(CLIENT_FINISHED_PAYLOAD));
    let mut tx = flight
        .client_traffic_key()
        .record_cipher(CpuFeatures::compile_time());
    let mut buf = vec![0u8; MIN_BUFFER_LEN];
    buf[HEADER_LEN..HEADER_LEN + 36].copy_from_slice(&out[..36]);
    let len = tx.seal(ContentType::Handshake, &mut buf, 36, 0).unwrap();
    assert_eq!(buf[..len], hex(CLIENT_FINISHED_RECORD));

    // the trace's EncryptedExtensions holds record_size_limit 2^14 + 1
    assert_eq!(done.alpn(), None);
    assert_eq!(done.record_size_limit(), Some(0x4001));
    let ap = |s: &[u8]| s.to_vec();
    assert_eq!(
        ap(done.client_application_traffic_secret().as_bytes()),
        hex(CLIENT_AP_TRAFFIC)
    );
    assert_eq!(
        ap(done.server_application_traffic_secret().as_bytes()),
        hex(SERVER_AP_TRAFFIC)
    );
    assert_eq!(
        ap(done.exporter_master_secret().as_bytes()),
        hex(EXPORTER_MASTER_SECRET)
    );
    assert_eq!(
        ap(done.resumption_master_secret().as_bytes()),
        hex(RESUMPTION_MASTER_SECRET)
    );
    let debug = format!("{done:?}");
    assert!(
        debug.starts_with("Established {") && !debug.contains("0x"),
        "{debug}"
    );

    // the application keys open and seal the trace's next records
    let (client_ap, server_ap) = done.into_traffic_secrets();
    let suite = Suite::AES_128_GCM_SHA256;
    let server_ap_key = server_ap.traffic_key(suite);
    assert_eq!(server_ap_key.key(), hex(SERVER_AP_KEY));
    assert_eq!(server_ap_key.iv(), &hex_array(SERVER_AP_IV));
    let client_ap_key = client_ap.traffic_key(suite);
    assert_eq!(client_ap_key.key(), hex(CLIENT_AP_KEY));
    assert_eq!(client_ap_key.iv(), &hex_array(CLIENT_AP_IV));
    let mut ticket = hex(SERVER_NST_RECORD);
    let mut rx = server_ap_key.record_cipher(CpuFeatures::portable());
    let opened = rx.open(&mut ticket).unwrap();
    assert_eq!(ticket[opened.range()], hex(SERVER_NST_PAYLOAD));
}

#[test]
fn the_flight_is_answered_once_and_only_when_complete() {
    let mut flight = trace_flight(trace_config(), AcceptAll, NOW);
    let messages = server_messages();
    let mut out = [0u8; 64];
    for message in &messages {
        assert_eq!(
            flight.finish(&mut out).err(),
            Some(Error::UnexpectedMessage)
        );
        let _ = flight.read(message).unwrap();
    }
    // a short buffer leaves the flight as it was
    for n in [0, 35] {
        let err = flight.finish(&mut out[..n]).err();
        assert_eq!(err, Some(Error::BufferTooSmall));
    }
    let done = flight.finish(&mut out[..36]).unwrap();
    assert_eq!(out[..36], hex(CLIENT_FINISHED_PAYLOAD));
    assert_eq!(done.written_len(), 36);
    assert_eq!(
        flight.finish(&mut out).err(),
        Some(Error::UnexpectedMessage)
    );
    let debug = format!("{flight:?}");
    assert!(debug.contains("Answered"), "{debug}");
    // nothing comes after the server's Finished
    assert_eq!(flight.read(&messages[3]), Err(Error::UnexpectedMessage));
}

/// The trace's chain against `torajs_x509::Verifier` with the certificate
/// as its own anchor: the path is found, but the certificate names "rsa"
/// in its subject and nothing in subjectAltName, so it is not valid for
/// "server" (RFC 9525 §6).
#[test]
fn the_x509_verifier_checks_the_name_and_the_time() {
    let der = trace_cert();
    let anchors = [TrustAnchor::from_cert_der(&der).unwrap()];
    let messages = server_messages();
    let cases = [
        (
            NOW,
            torajs_x509::Error::CertNotValidForName,
            AlertDescription::BadCertificate,
        ),
        (
            UnixTime::from_secs(1_900_000_000),
            torajs_x509::Error::CertExpired,
            AlertDescription::CertificateExpired,
        ),
    ];
    for (now, error, alert) in cases {
        let mut flight = trace_flight(trace_config(), Verifier::new(&anchors), now);
        let _ = flight.read(&messages[0]).unwrap();
        assert_eq!(flight.read(&messages[1]), Err(Error::Certificate(error)));
        assert_eq!(Error::Certificate(error).alert(), Some(alert));
    }
}

#[test]
fn the_key_schedule_hash_must_be_the_suites() {
    let hello = flight::trace_hello(trace_config());
    let server_hello = hex(SERVER_HELLO_PAYLOAD);
    let ServerHelloMessage::ServerHello(sh) = ServerHelloMessage::parse(&server_hello).unwrap()
    else {
        panic!("not a ServerHello");
    };
    let name = ServerName::try_from("server").unwrap();
    let check = ServerCheck::new(AcceptAll, NOW).with_server_name(name);
    let result = ServerFlight::<Sha384, _>::new(&hello, &sh, Transcript::new(), check);
    assert_eq!(result.err(), Some(Error::HashMismatch));
    assert_eq!(
        Error::HashMismatch.alert(),
        Some(AlertDescription::InternalError)
    );
    // the ServerHello itself is checked first
    let chacha = trace_config()
        .with_cipher_suites(&[CipherSuite::ChaCha20Poly1305Sha256])
        .unwrap();
    let other = flight::trace_hello(chacha);
    let check = ServerCheck::new(AcceptAll, NOW).with_server_name(name);
    let result = ServerFlight::<Sha256, _>::new(&other, &sh, Transcript::new(), check);
    assert_eq!(result.err(), Some(Error::IllegalParameter));
}

/// With `server_name` sent, the certificate is checked for that name,
/// which a name given as well must repeat; without one, a name must be
/// given.
#[test]
fn the_certificate_is_checked_for_the_name_sent() {
    let server_hello = hex(SERVER_HELLO_PAYLOAD);
    let ServerHelloMessage::ServerHello(sh) = ServerHelloMessage::parse(&server_hello).unwrap()
    else {
        panic!("not a ServerHello");
    };
    let named = flight::trace_hello(trace_config());
    let unnamed = flight::trace_hello(ClientConfig::new().with_middlebox_compatibility(false));
    let cases = [
        (&named, None, Some("DnsName(\"server\")")),
        (&named, Some("SERVER."), Some("DnsName(\"server\")")),
        (&named, Some("other"), None),
        (&named, Some("192.0.2.1"), None),
        (&unnamed, Some("192.0.2.1"), Some("IpAddress(192.0.2.1)")),
        (&unnamed, None, None),
    ];
    for (hello, given, checked) in cases {
        let given = given.map(|n| ServerName::try_from(n).unwrap());
        let verifier = trust_trace();
        let mut transcript = Transcript::new();
        transcript.update(&hex(CLIENT_HELLO_PAYLOAD));
        transcript.update(&hex(SERVER_HELLO_PAYLOAD));
        let mut check = ServerCheck::new(&verifier, NOW);
        if let Some(name) = given {
            check = check.with_server_name(name);
        }
        let flight = ServerFlight::<Sha256, _>::new(hello, &sh, transcript, check);
        let Some(checked) = checked else {
            assert_eq!(flight.err(), Some(Error::InvalidServerName), "{given:?}");
            continue;
        };
        let mut flight = flight.unwrap();
        // an empty EncryptedExtensions, which the client without a name
        // accepts too, then the trace's Certificate
        assert_eq!(flight.read(&[8, 0, 0, 2, 0, 0]), Ok(Progress::More));
        assert_eq!(flight.read(&server_messages()[1]), Ok(Progress::More));
        let calls = verifier.calls.borrow();
        assert!(calls[0].0.contains(checked), "{calls:?}");
    }
}

#[test]
fn messages_split_at_their_length() {
    assert_eq!(split_handshake_message(&[]), None);
    assert_eq!(split_handshake_message(&[20, 0, 0]), None);
    assert_eq!(split_handshake_message(&[20, 0, 0, 1]), None);
    let (m, rest) = split_handshake_message(&[20, 0, 0, 0, 7]).unwrap();
    assert_eq!((m, rest), (&[20, 0, 0, 0][..], &[7][..]));
    let (m, rest) = split_handshake_message(&[20, 0, 0, 1, 9]).unwrap();
    assert_eq!((m, rest), (&[20, 0, 0, 1, 9][..], &[][..]));
    // a header announcing 2^24 - 1 bytes waits for them
    assert_eq!(split_handshake_message(&[11, 0xff, 0xff, 0xff, 0]), None);
}

#[test]
fn certificate_errors_map_to_their_alerts() {
    use torajs_x509::Error as X;
    let cases = [
        (X::CertNotValidYet, AlertDescription::CertificateExpired),
        (X::UnknownIssuer, AlertDescription::UnknownCa),
        (
            X::UnsupportedSignatureAlgorithm,
            AlertDescription::UnsupportedCertificate,
        ),
        (
            X::UnsupportedPublicKey,
            AlertDescription::UnsupportedCertificate,
        ),
        (
            X::RequiredEkuNotFound,
            AlertDescription::UnsupportedCertificate,
        ),
        (
            X::UnsupportedCriticalExtension,
            AlertDescription::UnsupportedCertificate,
        ),
        (
            X::MaximumPathDepthExceeded,
            AlertDescription::CertificateUnknown,
        ),
        (
            X::MaximumSignatureChecksExceeded,
            AlertDescription::CertificateUnknown,
        ),
        (X::BadDer, AlertDescription::BadCertificate),
        (
            X::InvalidSignatureForPublicKey,
            AlertDescription::BadCertificate,
        ),
        (X::NameConstraintViolation, AlertDescription::BadCertificate),
    ];
    for (error, alert) in cases {
        assert_eq!(Error::Certificate(error).alert(), Some(alert), "{error:?}");
    }
    assert_eq!(
        Error::Certificate(X::UnknownIssuer).to_string(),
        "server certificate refused"
    );
}

#[test]
fn public_types_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<ServerFlight<'static, Sha256, AcceptAll>>();
    check::<torajs_tls::client::Established<'static, Sha256>>();
    check::<Progress>();
}
