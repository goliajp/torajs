//! Every refusal of a client's second flight by a server that asks for
//! its certificate, each with the alert RFC 8446 names for it.

#[path = "common/client_auth.rs"]
mod client_auth;
mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/server.rs"]
mod server;
#[path = "common/stepped.rs"]
mod stepped;

use client_auth::{
    CLIENT_CONTEXT, Check, ClientKey, Counting, Hand256, KEY_ENCIPHERMENT, P256_CERT, P521_CERT,
    PSS_CERT, RSA_CERT, RSA1024_CERT, RSA8192_CERT, SERVER_CONTEXT, SERVER_EKU, authed,
    certificate, chain, client_hello, drain, feed, optional, required,
};
use conn::seal;
use server::{ANCHORS, Kind, client_config, server_config};
use torajs_tls::record::ContentType;
use torajs_tls::server::{ClientCheck, RECOMMENDED_BUFFER_LEN};
use torajs_tls::{AlertDescription, Error, MIN_BUFFER_LEN, Rejection, SignatureScheme};
use torajs_x509::{Error as X, UnixTime};

/// The two buffers of a server.
struct Setup {
    r: Vec<u8>,
    s: Vec<u8>,
}

impl Setup {
    fn new() -> Self {
        Setup {
            r: vec![0; RECOMMENDED_BUFFER_LEN],
            s: vec![0; RECOMMENDED_BUFFER_LEN],
        }
    }
}

/// Sends `records(hand)` to a server with `check` after its flight and
/// checks that it fails with `error` and answers with its alert, or with
/// none for an alert received.
#[track_caller]
fn refused(check: Check<'_>, records: impl FnOnce(&mut Hand256) -> Vec<u8>, error: Error) {
    let mut b = Setup::new();
    let mut srv = authed(server_config(Kind::P256), check, &mut b.r, &mut b.s);
    let (hello, sent) = client_hello(client_config());
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    let bytes = records(&mut hand);
    assert_eq!(feed(&mut srv, &bytes), Err(error));
    let out = drain(&mut srv);
    let expected: Vec<_> = error
        .alert()
        .map(|a| (ContentType::Alert, vec![2, u8::from(a)]))
        .into_iter()
        .collect();
    assert_eq!(hand.open(&out), expected, "{error:?}");
    assert_eq!(srv.error(), Some(error));
    assert_eq!(srv.peer_signature_scheme(), None);
}

/// A `Certificate` alone in a record.
fn only(message: Vec<u8>) -> impl FnOnce(&mut Hand256) -> Vec<u8> {
    move |hand| hand.record(&message)
}

#[test]
fn finished_in_place_of_certificate() {
    let v = Counting::new();
    refused(
        required(&v),
        |h| {
            let f = h.finished();
            h.record(&f)
        },
        Error::UnexpectedMessage,
    );
}

#[test]
fn finished_in_place_of_certificate_verify() {
    let v = Counting::new();
    let flight = |h: &mut Hand256| {
        let cert = h.add(chain(&[P256_CERT]));
        let fin = h.finished();
        h.record(&[cert, fin].concat())
    };
    refused(required(&v), flight, Error::UnexpectedMessage);
}

#[test]
fn certificate_verify_after_empty_certificate() {
    let v = Counting::new();
    let flight = |h: &mut Hand256| {
        let cert = h.add(chain(&[]));
        let cv = h.certificate_verify(&ClientKey::p256(), CLIENT_CONTEXT);
        h.record(&[cert, cv].concat())
    };
    refused(optional(&v), flight, Error::UnexpectedMessage);
}

#[test]
fn certificate_context_not_empty() {
    let v = Counting::new();
    let cert = certificate(b"x", &[(P256_CERT, b"")]);
    refused(required(&v), only(cert), Error::IllegalParameter);
}

#[test]
fn certificate_entry_with_extension() {
    let v = Counting::new();
    // status_request: the server asked for no extension
    let cert = certificate(b"", &[(P256_CERT, &[0, 5, 0, 0])]);
    refused(required(&v), only(cert), Error::UnsupportedExtension);
}

#[test]
fn certificate_entry_empty() {
    let v = Counting::new();
    let cert = certificate(b"", &[(P256_CERT, b""), (b"", b"")]);
    refused(required(&v), only(cert), Error::DecodeError);
}

#[test]
fn certificate_garbage() {
    let v = Counting::new();
    refused(
        required(&v),
        only(chain(&[&b"\x30\x00"[..]])),
        Error::Certificate(X::BadDer),
    );
    assert_eq!(v.seen.calls.get(), 0);
}

#[test]
fn end_entity_key_unusable() {
    for (cert, floor) in [
        (P521_CERT, 1024),
        (RSA1024_CERT, 2048),
        (RSA8192_CERT, 1024),
        (PSS_CERT, 1024),
        (KEY_ENCIPHERMENT, 1024),
    ] {
        let v = Counting::new();
        let check = required(&v).with_min_rsa_bits(floor);
        refused(check, only(chain(&[cert])), Error::UnsupportedCertificate);
        assert_eq!(
            v.seen.calls.get(),
            0,
            "the verifier saw a key TLS cannot use"
        );
    }
    // the same floor lets the 1024-bit key reach the verifier
    let v = Counting::new();
    let cert = chain(&[RSA1024_CERT]);
    let mut b = Setup::new();
    let mut srv = authed(server_config(Kind::P256), required(&v), &mut b.r, &mut b.s);
    let (hello, sent) = client_hello(client_config());
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    feed(&mut srv, &hand.record(&cert)).unwrap();
    assert_eq!(v.seen.calls.get(), 1);
}

#[test]
fn too_many_intermediates() {
    let v = Counting::new();
    let mut certs = vec![P256_CERT];
    certs.extend(std::iter::repeat_n(client_auth::INT, 17));
    refused(
        required(&v),
        only(chain(&certs)),
        Error::UnsupportedCertificate,
    );
}

#[test]
fn certificate_that_does_not_fit_with_the_record_after_it() {
    // a receive buffer of MIN_BUFFER_LEN takes a Certificate of up to
    // MIN_BUFFER_LEN - 22 bytes, the rest coming in a record of its own;
    // here the record that brings the rest holds a Finished too
    let v = Counting::new();
    let (mut r, mut s) = (vec![0; MIN_BUFFER_LEN], vec![0; RECOMMENDED_BUFFER_LEN]);
    let mut srv = authed(server_config(Kind::P256), required(&v), &mut r, &mut s);
    let (hello, sent) = client_hello(client_config());
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    let len = MIN_BUFFER_LEN - 22 - 4;
    let mut cert = vec![11, (len >> 16) as u8, (len >> 8) as u8, len as u8];
    cert.resize(4 + len, 0);
    let (a, b) = cert.split_at(400);
    feed(&mut srv, &hand.record(a)).unwrap();
    let rest = [b, &hand.finished()].concat();
    let second = hand.record(&rest);
    assert_eq!(
        feed(&mut srv, &second),
        Err(Error::HandshakeMessageTooLarge)
    );
    assert_eq!(
        hand.open(&drain(&mut srv)),
        [(ContentType::Alert, vec![2, 47])]
    );
}

fn verifier_refusals(optional_mode: bool) {
    let past_expiry = UnixTime::from_secs(3_000_000_000);
    let cases = [
        (Some(&ANCHORS[..]), None, P256_CERT, X::UnknownIssuer),
        (None, Some(past_expiry), P256_CERT, X::CertExpired),
        (
            None,
            Some(UnixTime::from_secs(0)),
            P256_CERT,
            X::CertNotValidYet,
        ),
        (None, None, SERVER_EKU, X::RequiredEkuNotFound),
    ];
    for (anchors, now, cert, x) in cases {
        let mut v = Counting::new();
        if let Some(anchors) = anchors {
            v.anchors = anchors;
        }
        let now = now.unwrap_or(server::NOW);
        let check = if optional_mode {
            ClientCheck::optional(&v, now)
        } else {
            ClientCheck::required(&v, now)
        };
        refused(check, only(chain(&[cert])), Error::Certificate(x));
    }
    let alerts: Vec<_> = [
        X::UnknownIssuer,
        X::CertExpired,
        X::CertNotValidYet,
        X::RequiredEkuNotFound,
    ]
    .map(|x| Error::Certificate(x).alert().unwrap())
    .to_vec();
    assert_eq!(
        alerts,
        [
            AlertDescription::UnknownCa,
            AlertDescription::CertificateExpired,
            AlertDescription::CertificateExpired,
            AlertDescription::UnsupportedCertificate,
        ]
    );
}

#[test]
fn verifier_refuses() {
    verifier_refusals(false);
}

#[test]
fn verifier_refuses_in_optional_mode() {
    verifier_refusals(true);
}

#[test]
fn verifier_names_the_alert() {
    let mut v = Counting::new();
    v.refuse = Rejection::with_alert(AlertDescription::AccessDenied);
    let error = Error::CertificateRejected(AlertDescription::AccessDenied);
    refused(required(&v), only(chain(&[P256_CERT])), error);
    assert_eq!(v.seen.calls.get(), 1);
}

#[test]
fn certificate_verify_scheme_refused() {
    let p256 = ClientKey::p256();
    // the key's scheme left out of the request
    let v = Counting::new();
    let check = required(&v)
        .with_signature_schemes(&[SignatureScheme::RsaPssRsaeSha256])
        .unwrap();
    let flight = |h: &mut Hand256| {
        let cert = h.add(chain(&[P256_CERT]));
        let cv = h.certificate_verify(&p256, CLIENT_CONTEXT);
        h.record(&[cert, cv].concat())
    };
    refused(check, flight, Error::IllegalParameter);
    // PKCS #1 v1.5, which the default request lists for certificates
    // only, and an ECDSA scheme with an RSA key
    let rsa = ClientKey::rsa();
    for (cert, code) in [(RSA_CERT, 0x0401u16), (RSA_CERT, 0x0403)] {
        let v = Counting::new();
        let flight = |h: &mut Hand256| {
            let c = h.add(chain(&[cert]));
            let mut cv = h.certificate_verify(&rsa, CLIENT_CONTEXT);
            cv[4..6].copy_from_slice(&code.to_be_bytes());
            h.record(&[c, cv].concat())
        };
        refused(required(&v), flight, Error::IllegalParameter);
    }
}

#[test]
fn pkcs1_only_request_refuses_the_certificate_verify() {
    // the configuration is accepted, the signature is not (§4.4.3)
    for scheme in [
        SignatureScheme::RsaPkcs1Sha256,
        SignatureScheme::RsaPkcs1Sha384,
        SignatureScheme::RsaPkcs1Sha512,
    ] {
        let v = Counting::new();
        let check = required(&v)
            .with_signature_schemes(Box::leak(Box::new([scheme])))
            .unwrap();
        let rsa = ClientKey::rsa();
        let flight = |h: &mut Hand256| {
            let c = h.add(chain(&[RSA_CERT]));
            let mut cv = h.certificate_verify(&rsa, CLIENT_CONTEXT);
            cv[4..6].copy_from_slice(&u16::from(scheme).to_be_bytes());
            h.record(&[c, cv].concat())
        };
        refused(check, flight, Error::IllegalParameter);
    }
}

#[test]
fn certificate_verify_with_the_server_context() {
    let v = Counting::new();
    let flight = |h: &mut Hand256| {
        let cert = h.add(chain(&[P256_CERT]));
        let cv = h.certificate_verify(&ClientKey::p256(), SERVER_CONTEXT);
        h.record(&[cert, cv].concat())
    };
    refused(required(&v), flight, Error::BadSignature);
}

#[test]
fn certificate_verify_signature_wrong() {
    let v = Counting::new();
    let flight = |h: &mut Hand256| {
        let cert = h.add(chain(&[RSA_CERT]));
        let mut cv = h.certificate_verify(&ClientKey::rsa(), CLIENT_CONTEXT);
        let last = cv.len() - 1;
        cv[last] ^= 1;
        h.record(&[cert, cv].concat())
    };
    refused(required(&v), flight, Error::BadSignature);
}

#[test]
fn finished_over_the_wrong_transcript() {
    let v = Counting::new();
    let flight = |h: &mut Hand256| {
        // the Finished covers the server's flight only
        let fin = h.finished();
        let cert = h.add(chain(&[P256_CERT]));
        let cv = h.certificate_verify(&ClientKey::p256(), CLIENT_CONTEXT);
        h.record(&[cert, cv, fin].concat())
    };
    refused(required(&v), flight, Error::BadFinished);
}

#[test]
fn alert_in_place_of_the_certificate() {
    let cases = [
        (
            vec![vec![2u8, 42]],
            Error::PeerAlert(AlertDescription::BadCertificate),
        ),
        (
            vec![vec![1, 0]],
            Error::PeerAlert(AlertDescription::CloseNotify),
        ),
        (
            vec![vec![1, 90], vec![1, 0]],
            Error::PeerAlert(AlertDescription::CloseNotify),
        ),
    ];
    for (alerts, error) in cases {
        let v = Counting::new();
        let flight = |h: &mut Hand256| {
            alerts
                .iter()
                .flat_map(|a| seal(&mut h.tx, ContentType::Alert, a))
                .collect()
        };
        // an alert received is answered by none
        refused(required(&v), flight, error);
    }
}

#[test]
fn application_data_before_the_certificate() {
    let v = Counting::new();
    let flight = |h: &mut Hand256| seal(&mut h.tx, ContentType::ApplicationData, b"early");
    refused(required(&v), flight, Error::UnexpectedMessage);
}
