//! What a credential must not change, and the requests it cannot
//! answer: a server that asks for nothing, a client without a
//! credential, a request without a scheme the credential signs with, and
//! a flight the send buffer cannot hold.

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

use client_auth::{Counting, INT, VIA_INT, authed, optional, required};
use client_cred::{P256, Trace, bufs, client, p256, pump, records, rsa};
use server::{CPU, Counter, Kind, client_config, server_config};
use torajs_tls::server::RECOMMENDED_BUFFER_LEN;
use torajs_tls::{AlertDescription, Credential, Error, MIN_BUFFER_LEN, SignatureScheme};

/// Everything a client sends up to the end of the handshake, with a
/// server that asks for a certificate (`asks`) or does not.
fn sent_by(credential: Option<Credential<'static>>, asks: bool) -> (Vec<Vec<u8>>, Option<Error>) {
    let verifier = Counting::new();
    let (mut sr, mut ss) = bufs();
    let (mut cr, mut cs) = bufs();
    let mut c = client(client_config(), credential, &mut cr, &mut cs);
    let trace = if asks {
        let mut s = authed(
            server_config(Kind::P256),
            optional(&verifier),
            &mut sr,
            &mut ss,
        );
        let trace = pump(&mut c, &mut s);
        assert_eq!(s.peer_signature_scheme(), None);
        trace
    } else {
        let mut s = torajs_tls::server::Connection::new(
            server_config(Kind::P256),
            &mut Counter(2),
            CPU,
            &mut sr,
            &mut ss,
        )
        .unwrap();
        pump(&mut c, &mut s)
    };
    assert!(!c.is_handshaking());
    assert_eq!(c.local_signature_scheme(), None);
    (trace.client, trace.client_error.or(trace.server_error))
}

#[test]
fn a_server_that_asks_for_nothing_gets_the_same_bytes_with_and_without_a_credential() {
    let (without, error) = sent_by(None, false);
    assert_eq!(error, None);
    for credential in [rsa(), p256()] {
        assert_eq!(sent_by(Some(credential), false), (without.clone(), None));
    }
    // the hello, then the dummy change_cipher_spec and the Finished alone
    assert_eq!(without.len(), 2);
    assert_eq!(records(&without[1]), [(20, 1), (23, 36 + 17)]);
}

#[test]
fn a_client_without_a_credential_answers_a_request_with_an_empty_certificate() {
    let (sent, error) = sent_by(None, true);
    assert_eq!(error, None);
    // one record holds the eight bytes of the empty Certificate and the
    // Finished
    assert_eq!(records(&sent[1]), [(20, 1), (23, 8 + 36 + 17)]);
}

/// A handshake in which the server asks with `schemes` alone.
fn refused(credential: Credential<'static>, schemes: &'static [SignatureScheme]) -> (Trace, usize) {
    let verifier = Counting::new();
    let (mut sr, mut ss) = bufs();
    let (mut cr, mut cs) = bufs();
    let check = required(&verifier).with_signature_schemes(schemes).unwrap();
    let mut s = authed(server_config(Kind::P256), check, &mut sr, &mut ss);
    let mut c = client(client_config(), Some(credential), &mut cr, &mut cs);
    let trace = pump(&mut c, &mut s);
    assert_eq!(c.error(), trace.client_error);
    assert_eq!(c.local_signature_scheme(), None);
    (trace, verifier.seen.calls.get())
}

#[test]
fn a_request_without_a_scheme_of_the_credential_fails_the_handshake() {
    let cases: [(Credential<'static>, &'static [SignatureScheme]); 3] = [
        // PKCS #1 v1.5 is never chosen, even when it is all the server lists
        (rsa(), &[SignatureScheme::RsaPkcs1Sha256]),
        (rsa(), &[SignatureScheme::EcdsaSecp256r1Sha256]),
        (p256(), &[SignatureScheme::RsaPssRsaeSha256]),
    ];
    for (credential, schemes) in cases {
        let (trace, verified) = refused(credential, schemes);
        assert_eq!(
            trace.client_error,
            Some(Error::HandshakeFailure),
            "{schemes:?}"
        );
        // the client sends its alert and no Certificate: the server never
        // gets a chain to check
        assert_eq!(
            trace.server_error,
            Some(Error::PeerAlert(AlertDescription::HandshakeFailure))
        );
        assert_eq!(verified, 0);
        // the dummy change_cipher_spec, then the alert alone, under the
        // handshake key
        assert_eq!(records(&trace.client[1]), [(20, 1), (23, 2 + 17)]);
    }
}

#[test]
fn a_flight_longer_than_the_send_buffer_is_refused() {
    let verifier = Counting::new();
    let (mut sr, mut ss) = bufs();
    let (mut cr, mut cs) = (vec![0; RECOMMENDED_BUFFER_LEN], vec![0; MIN_BUFFER_LEN]);
    let mut s = authed(
        server_config(Kind::P256),
        required(&verifier),
        &mut sr,
        &mut ss,
    );
    let chain: &'static [&'static [u8]] = Vec::leak([&[VIA_INT][..], &[INT; 24][..]].concat());
    assert!(chain.iter().map(|c| c.len()).sum::<usize>() > MIN_BUFFER_LEN);
    let credential = Credential::new(chain, &P256).unwrap();
    let mut c = client(client_config(), Some(credential), &mut cr, &mut cs);
    let trace = pump(&mut c, &mut s);
    assert_eq!(trace.client_error, Some(Error::BufferTooSmall));
    assert_eq!(
        trace.server_error,
        Some(Error::PeerAlert(AlertDescription::InternalError))
    );
    assert_eq!(verifier.seen.calls.get(), 0);
}
