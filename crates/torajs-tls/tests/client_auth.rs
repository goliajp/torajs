//! A client that answers a `CertificateRequest` with its credential,
//! against this crate's server: RSASSA-PSS and ECDSA, a chain with an
//! intermediate, after a `HelloRetryRequest`, across several records, and
//! a signature the server must refuse.

#[path = "common/client_auth.rs"]
mod client_auth;
#[path = "common/client_cred.rs"]
mod client_cred;
mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/server.rs"]
mod server;
#[path = "common/stepped.rs"]
mod stepped;

use client_auth::{Authed, Counting, INT, VIA_INT, authed, required};
use client_cred::{P256, bufs, client, hello, p256, p384, pump, records, rsa};
use conn::{plain_record, seal};
use server::{CPU, Kind, client_config, server_config};
use torajs_tls::record::ContentType;
use torajs_tls::{CipherSuite, Credential, Error, NamedGroup, SignatureScheme};

/// Runs a handshake in which the server requires a certificate and the
/// client has `credential`; checks that both sides agree on `scheme`
/// and that data flows.
fn authenticates(credential: Credential<'static>, scheme: SignatureScheme) -> Vec<Vec<u8>> {
    let verifier = Counting::new();
    let (mut sr, mut ss) = bufs();
    let (mut cr, mut cs) = bufs();
    let mut s: Authed<'_, '_> = authed(
        server_config(Kind::P256),
        required(&verifier),
        &mut sr,
        &mut ss,
    );
    let mut c = client(client_config(), Some(credential), &mut cr, &mut cs);
    let trace = pump(&mut c, &mut s);
    assert_eq!((trace.client_error, trace.server_error), (None, None));
    assert!(!c.is_handshaking() && !s.is_handshaking());
    assert_eq!(c.local_signature_scheme(), Some(scheme));
    assert_eq!(s.peer_signature_scheme(), Some(scheme));
    assert_eq!(verifier.seen.calls.get(), 1);
    let sent: Vec<Vec<u8>> = credential.chain()[1..].iter().map(|c| c.to_vec()).collect();
    assert_eq!(*verifier.seen.intermediates.borrow(), sent);

    conn::write(&mut c, b"ping");
    pump(&mut c, &mut s);
    assert_eq!(s.read_plain(), b"ping");
    trace.client
}

#[test]
fn an_rsa_credential_signs_with_rsassa_pss() {
    authenticates(rsa(), SignatureScheme::RsaPssRsaeSha256);
}

#[test]
fn a_p256_credential_signs_with_ecdsa() {
    authenticates(p256(), SignatureScheme::EcdsaSecp256r1Sha256);
}

#[test]
fn a_p384_credential_signs_with_ecdsa() {
    authenticates(p384(), SignatureScheme::EcdsaSecp384r1Sha384);
}

#[test]
fn a_chain_goes_out_whole() {
    let chain = Credential::new(&[VIA_INT, INT], &P256).unwrap();
    authenticates(chain, SignatureScheme::EcdsaSecp256r1Sha256);
}

#[test]
fn the_credential_signs_with_the_schemes_it_is_given() {
    let credential = rsa()
        .with_signing_schemes(&[SignatureScheme::RsaPssRsaeSha384])
        .unwrap();
    authenticates(credential, SignatureScheme::RsaPssRsaeSha384);
}

#[test]
fn a_certificate_follows_a_hello_retry_request() {
    let verifier = Counting::new();
    let (mut sr, mut ss) = bufs();
    let (mut cr, mut cs) = bufs();
    let server = server_config(Kind::P256)
        .with_groups(&[NamedGroup::Secp256r1])
        .unwrap();
    let mut s = authed(server, required(&verifier), &mut sr, &mut ss);
    let config = client_config()
        .with_groups(&[NamedGroup::X25519, NamedGroup::Secp256r1])
        .unwrap();
    let mut c = client(config, Some(rsa()), &mut cr, &mut cs);
    let trace = pump(&mut c, &mut s);
    assert_eq!((trace.client_error, trace.server_error), (None, None));
    assert!(c.hello_retried() && s.hello_retried());
    assert!(!c.is_handshaking() && !s.is_handshaking());
    let scheme = Some(SignatureScheme::RsaPssRsaeSha256);
    assert_eq!(c.local_signature_scheme(), scheme);
    assert_eq!(s.peer_signature_scheme(), scheme);
    assert_eq!(verifier.seen.calls.get(), 1);
}

#[test]
fn the_flight_is_split_into_records_within_the_send_cap() {
    let verifier = Counting::new();
    let (mut sr, mut ss) = bufs();
    let (mut cr, mut cs) = bufs();
    let mut s = authed(
        server_config(Kind::P256),
        required(&verifier),
        &mut sr,
        &mut ss,
    );
    let credential = Credential::new(&[VIA_INT, INT], &P256).unwrap();
    let mut c = client(client_config(), Some(credential), &mut cr, &mut cs);
    c.set_max_send_fragment(512).unwrap();
    let trace = pump(&mut c, &mut s);
    assert_eq!((trace.client_error, trace.server_error), (None, None));
    assert!(!c.is_handshaking() && !s.is_handshaking());
    assert_eq!(
        s.peer_signature_scheme(),
        Some(SignatureScheme::EcdsaSecp256r1Sha256)
    );

    // the dummy change_cipher_spec, then the flight: full records of 512
    // bytes of content (and the type byte and the tag), then the rest
    let flight = records(&trace.client[1]);
    assert_eq!(flight[0], (20, 1));
    let protected = &flight[1..];
    assert!(protected.len() > 2, "{flight:?}");
    let (last, full) = protected.split_last().unwrap();
    assert!(full.iter().all(|&r| r == (23, 512 + 17)), "{flight:?}");
    assert!(last.0 == 23 && last.1 <= 512 + 17);
    let content: usize = protected.iter().map(|r| r.1 - 17).sum();
    assert!(content > VIA_INT.len() + INT.len());
}

#[test]
fn a_signature_with_one_bit_flipped_is_a_bad_signature() {
    for flip in [false, true] {
        let verifier = Counting::new();
        let (mut sr, mut ss) = bufs();
        let mut s = authed(
            server_config(Kind::P256),
            required(&verifier),
            &mut sr,
            &mut ss,
        );
        let config = client_config()
            .with_cipher_suites(&[CipherSuite::Aes128GcmSha256])
            .unwrap();
        let hello = hello(config, Some(rsa()));
        let mut sent = vec![0; 2048];
        let len = hello.encode(&mut sent).unwrap();
        sent.truncate(len);
        client_auth::feed(&mut s, &plain_record(22, &sent)).unwrap();
        let out = client_auth::drain(&mut s);

        // this crate's client reads the server's flight and writes its
        // Certificate, CertificateVerify and Finished
        let (mut flight, _) = stepped::read_flight(&hello, &sent, &out);
        let mut answer = vec![0; flight.client_flight_len()];
        let len = flight.finish(&mut answer).unwrap().written_len();
        answer.truncate(len);
        if flip {
            // the last byte of the signature: the Finished of 36 bytes follows
            let at = answer.len() - 36 - 1;
            answer[at] ^= 1;
        }
        let mut tx = flight.client_traffic_key().record_cipher(CPU);
        let record = seal(&mut tx, ContentType::Handshake, &answer);
        let fed = client_auth::feed(&mut s, &record);
        assert_eq!(fed.err(), flip.then_some(Error::BadSignature));
        assert_eq!(s.error(), flip.then_some(Error::BadSignature));
        assert!(!s.is_handshaking());
        let signed = Some(SignatureScheme::RsaPssRsaeSha256);
        assert_eq!(s.peer_signature_scheme(), if flip { None } else { signed });
        assert_eq!(verifier.seen.calls.get(), 1);
    }
}
