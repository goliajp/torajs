//! A server that asks for the client's certificate: the
//! `CertificateRequest` in its flight, the client's `Certificate`,
//! `CertificateVerify` and `Finished` in the required and the optional
//! mode, over SHA-256 and SHA-384, after a `HelloRetryRequest`, across
//! record boundaries, and with this crate's own client.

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
    Authed, ClientKey, Counting, Hand256, Hand384, INT, P256_CERT, RSA_CERT, VIA_INT, authed,
    chain, client_hello, drain, feed, optional, required,
};
use common::{join, split};
use conn::seal;
use server::{CPU, Counter, Kind, client_config, server_config};
use stepped::CCS;
use torajs_tls::client::{self, ServerCheck};
use torajs_tls::record::ContentType;
use torajs_tls::server::{
    ClientCheck, Connection, NoClientAuth, RECOMMENDED_BUFFER_LEN, ServerConfig,
};
use torajs_tls::{CipherSuite, Error, MIN_BUFFER_LEN, NamedGroup, SignatureScheme};
use torajs_x509::Verifier;

fn bufs() -> (Vec<u8>, Vec<u8>) {
    (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    )
}

/// Checks that the server completed the handshake, with the client
/// authenticated by `scheme` (or not at all).
#[track_caller]
fn complete(s: &Authed<'_, '_>, scheme: Option<SignatureScheme>) {
    assert_eq!(s.error(), None);
    assert!(!s.is_handshaking());
    assert_eq!(s.peer_signature_scheme(), scheme);
}

#[test]
fn plain_connection_pays_nothing() {
    use std::mem::size_of;
    let plain = size_of::<Connection<'static, 'static>>();
    let authed = size_of::<Connection<'static, 'static, ClientCheck<'static, Verifier<'static>>>>();
    let client = size_of::<client::Connection<'static, 'static, Verifier<'static>>>();
    eprintln!("size_of: server plain {plain}, server with ClientCheck {authed}, client {client}");
    assert_eq!(size_of::<NoClientAuth>(), 0);
    assert!(authed > plain);

    // the flight of a connection made with new carries no CertificateRequest
    let (mut r, mut s) = bufs();
    let mut srv = stepped::new_server(server_config(Kind::P256), &mut r, &mut s);
    let (hello, sent) = client_hello(client_config());
    let hand = Hand256::start(&mut srv, hello, &sent);
    let types: Vec<u8> = hand.server_messages.iter().map(|m| m[0]).collect();
    assert_eq!(types, [8, 11, 15, 20]);
    assert_eq!(srv.peer_signature_scheme(), None);
    assert!(format!("{srv:?}").contains("client_auth: false"));
}

#[test]
fn request_follows_encrypted_extensions() {
    const SCHEMES: &[SignatureScheme] = &[
        SignatureScheme::EcdsaSecp256r1Sha256,
        SignatureScheme::RsaPssRsaeSha256,
    ];
    let v = Counting::new();
    let check = required(&v).with_signature_schemes(SCHEMES).unwrap();
    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::P256), check, &mut r, &mut s);
    assert!(format!("{srv:?}").contains("client_auth: true"));
    let (hello, sent) = client_hello(client_config());
    // the crate's client checks the server's signature and Finished over
    // the transcript with the request in it
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    let types: Vec<u8> = hand.server_messages.iter().map(|m| m[0]).collect();
    assert_eq!(types, [8, 13, 11, 15, 20]);
    // empty context, signature_algorithms alone, listing the check's schemes
    let request = [13, 0, 0, 13, 0, 0, 10, 0, 13, 0, 6, 0, 4, 4, 3, 8, 4];
    assert_eq!(hand.server_messages[1], request);
    assert!(srv.is_handshaking());
    let flight = hand.second_flight(&[P256_CERT], Some(&ClientKey::p256()));
    feed(&mut srv, &flight).unwrap();
    complete(&srv, Some(SignatureScheme::EcdsaSecp256r1Sha256));
}

#[test]
fn request_names_certificate_authorities() {
    const NAMES: &[&[u8]] = &[&[0x30, 0x00], &[0x30, 0x01, 0x05]];
    let v = Counting::new();
    let check = required(&v)
        .with_signature_schemes(&[SignatureScheme::EcdsaSecp256r1Sha256])
        .unwrap()
        .with_certificate_authorities(NAMES)
        .unwrap();
    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::P256), check, &mut r, &mut s);
    let (hello, sent) = client_hello(client_config());
    // the crate's client ignores the names; the handshake completing shows
    // both sides hashed the same request
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    let request = [
        13, 0, 0, 26, 0, 0, 23, 0, 13, 0, 4, 0, 2, 4, 3, 0, 47, 0, 11, 0, 9, 0, 2, 0x30, 0, 0, 3,
        0x30, 1, 5,
    ];
    assert_eq!(hand.server_messages[1], request);
    let flight = hand.second_flight(&[P256_CERT], Some(&ClientKey::p256()));
    feed(&mut srv, &flight).unwrap();
    complete(&srv, Some(SignatureScheme::EcdsaSecp256r1Sha256));
}

#[test]
fn flight_with_request_needs_room() {
    // a second certificate whose length is chosen so that the flight
    // without a request just fits the send buffer
    let key = server::key(Kind::P256);
    let fits = |pad: usize, with_request: bool| {
        let filler = vec![0x30; pad];
        let certs: Vec<&[u8]> = vec![server::P256_CERT, &filler];
        let config = ServerConfig::new(&certs, key).unwrap();
        let (mut r, mut s) = (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN]);
        let (_, sent) = client_hello(client_config());
        let record = conn::plain_record(stepped::HS, &sent);
        let v = Counting::new();
        if with_request {
            let mut srv = Connection::with_client_check(
                config,
                required(&v),
                &mut Counter(2),
                CPU,
                &mut r,
                &mut s,
            )
            .unwrap();
            let result = feed(&mut srv, &record);
            (result, drain(&mut srv))
        } else {
            let mut srv = Connection::new(config, &mut Counter(2), CPU, &mut r, &mut s).unwrap();
            let result = feed(&mut srv, &record);
            (result, drain(&mut srv))
        }
    };
    // the longest filler the flight without a request takes
    let (mut lo, mut hi) = (0, MIN_BUFFER_LEN);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if fits(mid, false).0.is_ok() {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    assert!(fits(lo, false).0.is_ok());
    let (result, out) = fits(lo, true);
    assert_eq!(result, Err(Error::BufferTooSmall));
    // no part of the flight went out, only the alert, in the clear
    assert_eq!(out, stepped::alert(80));
}

#[test]
fn optional_with_certificate() {
    for (cert, key) in [(P256_CERT, ClientKey::p256()), (RSA_CERT, ClientKey::rsa())] {
        let v = Counting::new();
        let (mut r, mut s) = bufs();
        let mut srv = authed(server_config(Kind::P256), optional(&v), &mut r, &mut s);
        let (hello, sent) = client_hello(client_config());
        let mut hand = Hand256::start(&mut srv, hello, &sent);
        let flight = hand.second_flight(&[cert], Some(&key));
        feed(&mut srv, &flight).unwrap();
        complete(&srv, Some(key.scheme()));
        assert_eq!(v.seen.calls.get(), 1);
    }
}

#[test]
fn optional_without_certificate() {
    let v = Counting::new();
    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::P256), optional(&v), &mut r, &mut s);
    let (hello, sent) = client_hello(client_config());
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    let flight = hand.second_flight(&[], None);
    feed(&mut srv, &flight).unwrap();
    complete(&srv, None);
    assert_eq!(v.seen.calls.get(), 0);
}

#[test]
fn required_without_certificate() {
    let v = Counting::new();
    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::P256), required(&v), &mut r, &mut s);
    let (hello, sent) = client_hello(client_config());
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    let flight = hand.second_flight(&[], None);
    assert_eq!(feed(&mut srv, &flight), Err(Error::CertificateRequired));
    assert_eq!(
        Error::CertificateRequired.alert(),
        Some(torajs_tls::AlertDescription::CertificateRequired)
    );
    let out = drain(&mut srv);
    assert_eq!(hand.open(&out), [(ContentType::Alert, vec![2, 116])]);
    assert_eq!(srv.peer_signature_scheme(), None);
}

#[test]
fn required_refuses_this_crates_client() {
    // this crate's client answers a CertificateRequest with an empty
    // Certificate
    let v = Counting::new();
    let (mut sr, mut ss) = bufs();
    let mut srv = authed(server_config(Kind::P256), required(&v), &mut sr, &mut ss);
    let (mut cr, mut cs) = (
        vec![0; client::RECOMMENDED_BUFFER_LEN],
        vec![0; MIN_BUFFER_LEN],
    );
    let hello = client::ClientHello::new(client_config(), &mut Counter(1)).unwrap();
    let check = ServerCheck::new(Verifier::new(&server::ANCHORS[..]), server::NOW);
    let mut c = client::Connection::new(hello, check, CPU, &mut cr, &mut cs).unwrap();
    let mut server_error = None;
    let mut client_error = None;
    for _ in 0..8 {
        let out = c.send_buf().to_vec();
        c.send_ack(out.len()).unwrap();
        if let Err(e) = feed(&mut srv, &out) {
            server_error.get_or_insert(e);
        }
        let back = drain(&mut srv);
        if !back.is_empty() {
            c.recv_buf()[..back.len()].copy_from_slice(&back);
            if let Err(e) = c.recv_ack(back.len()) {
                client_error.get_or_insert(e);
                break;
            }
        }
    }
    assert_eq!(server_error, Some(Error::CertificateRequired));
    assert_eq!(
        client_error,
        Some(Error::PeerAlert(
            torajs_tls::AlertDescription::CertificateRequired
        ))
    );
}

#[test]
fn required_with_certificate() {
    let v = Counting::new();
    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::Rsa), required(&v), &mut r, &mut s);
    let (hello, sent) = client_hello(client_config());
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    let flight = hand.second_flight(&[RSA_CERT], Some(&ClientKey::rsa()));
    feed(&mut srv, &flight).unwrap();
    complete(&srv, Some(SignatureScheme::RsaPssRsaeSha256));
    // the client's application traffic key is in place
    let data = seal(&mut hand.app_tx, ContentType::ApplicationData, b"ping");
    feed(&mut srv, &data).unwrap();
    assert_eq!(srv.read_plain(), b"ping");
}

#[test]
fn chain_with_intermediate() {
    let v = Counting::new();
    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::P256), required(&v), &mut r, &mut s);
    let (hello, sent) = client_hello(client_config());
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    let flight = hand.second_flight(&[VIA_INT, INT], Some(&ClientKey::p256()));
    feed(&mut srv, &flight).unwrap();
    complete(&srv, Some(SignatureScheme::EcdsaSecp256r1Sha256));
    assert_eq!(*v.seen.intermediates.borrow(), [INT.to_vec()]);
}

#[test]
fn chain_signature_outside_the_requested_schemes() {
    // the end entity's key is P-256, the root that signed it RSA
    let v = Counting::new();
    let check = required(&v)
        .with_signature_schemes(&[SignatureScheme::EcdsaSecp256r1Sha256])
        .unwrap();
    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::P256), check, &mut r, &mut s);
    let (hello, sent) = client_hello(client_config());
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    let flight = hand.second_flight(&[P256_CERT], Some(&ClientKey::p256()));
    feed(&mut srv, &flight).unwrap();
    complete(&srv, Some(SignatureScheme::EcdsaSecp256r1Sha256));
}

#[test]
fn after_hello_retry_request() {
    // a key share in P-256 only, and a server that takes X25519 only
    let config = client_config()
        .with_groups(&[NamedGroup::Secp256r1, NamedGroup::X25519])
        .unwrap();
    let server = server_config(Kind::P256)
        .with_groups(&[NamedGroup::X25519])
        .unwrap();
    let v = Counting::new();
    let (mut r, mut s) = bufs();
    let mut store = [0u16; 64];
    let mut srv = authed(server, required(&v), &mut r, &mut s);
    srv.keep_peer_signature_algorithms(&mut store).unwrap();
    let (hello, sent) = client_hello(config);
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    assert!(srv.hello_retried());
    let offered: Vec<u16> = SignatureScheme::DEFAULT.iter().map(|s| s.code()).collect();
    assert_eq!(srv.peer_signature_algorithms(), offered);
    let flight = hand.second_flight(&[P256_CERT], Some(&ClientKey::p256()));
    feed(&mut srv, &flight).unwrap();
    complete(&srv, Some(SignatureScheme::EcdsaSecp256r1Sha256));
}

#[test]
fn under_sha384() {
    let config = client_config()
        .with_cipher_suites(&[CipherSuite::Aes256GcmSha384])
        .unwrap();
    let v = Counting::new();
    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::P384), required(&v), &mut r, &mut s);
    let (hello, sent) = client_hello(config);
    let mut hand = Hand384::start(&mut srv, hello, &sent);
    let flight = hand.second_flight(&[P256_CERT], Some(&ClientKey::p256()));
    feed(&mut srv, &flight).unwrap();
    complete(&srv, Some(SignatureScheme::EcdsaSecp256r1Sha256));
}

#[test]
fn second_flight_record_boundaries() {
    // (Certificate, CertificateVerify, Finished): all in one record, each
    // in its own, and the Certificate cut in two
    for layout in 0..3 {
        let v = Counting::new();
        let (mut r, mut s) = bufs();
        let mut srv = authed(server_config(Kind::P256), required(&v), &mut r, &mut s);
        let (hello, sent) = client_hello(client_config());
        let mut hand = Hand256::start(&mut srv, hello, &sent);
        let cert = hand.add(chain(&[P256_CERT]));
        let cv = hand.certificate_verify(&ClientKey::p256(), client_auth::CLIENT_CONTEXT);
        let cv = hand.add(cv);
        let fin = hand.finished();
        let records = match layout {
            0 => vec![hand.record(&[&cert[..], &cv, &fin].concat())],
            1 => vec![hand.record(&cert), hand.record(&cv), hand.record(&fin)],
            _ => {
                let (a, b) = cert.split_at(100);
                vec![hand.record(a), hand.record(&[b, &cv, &fin].concat())]
            }
        };
        for record in &records {
            feed(&mut srv, record).unwrap();
        }
        complete(&srv, Some(SignatureScheme::EcdsaSecp256r1Sha256));
    }
}

#[test]
fn ccs_before_the_client_certificate() {
    let v = Counting::new();
    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::P256), required(&v), &mut r, &mut s);
    let (hello, sent) = client_hello(client_config());
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    feed(&mut srv, &CCS).unwrap();
    let flight = hand.second_flight(&[P256_CERT], Some(&ClientKey::p256()));
    feed(&mut srv, &flight).unwrap();
    complete(&srv, Some(SignatureScheme::EcdsaSecp256r1Sha256));
}

#[test]
fn early_data_skipped_before_the_certificate() {
    let (hello, original) = client_hello(client_config());
    let (head, mut exts) = split(&original);
    // early_data, empty, before pre_shared_key would be (none is sent)
    exts.push((42, Vec::new()));
    let sent = join(&head, &exts);
    let v = Counting::new();
    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::P256), required(&v), &mut r, &mut s);
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    // a 0-RTT record under a key the server does not have
    let mut early = vec![23, 3, 3, 0, 40];
    early.extend([0x5a; 40]);
    feed(&mut srv, &early).unwrap();
    let flight = hand.second_flight(&[P256_CERT], Some(&ClientKey::p256()));
    feed(&mut srv, &flight).unwrap();
    complete(&srv, Some(SignatureScheme::EcdsaSecp256r1Sha256));
}

#[test]
fn certificate_after_the_handshake() {
    let v = Counting::new();
    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::P256), optional(&v), &mut r, &mut s);
    let (hello, sent) = client_hello(client_config());
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    let flight = hand.second_flight(&[], None);
    feed(&mut srv, &flight).unwrap();
    complete(&srv, None);
    let late = seal(
        &mut hand.app_tx,
        ContentType::Handshake,
        &chain(&[P256_CERT]),
    );
    assert_eq!(feed(&mut srv, &late), Err(Error::UnexpectedMessage));
}
