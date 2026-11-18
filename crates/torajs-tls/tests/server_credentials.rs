//! A server with several credentials: it authenticates with the first
//! one that has a signing scheme the client lists, whether the others
//! fail on the kind of key, the ECDSA curve or the credential's own
//! signing schemes; refuses with `handshake_failure` when none has one
//! (§4.1.1, §4.4.2.2); chooses again after a `HelloRetryRequest`; and
//! leaves `supported_groups` and client authentication out of the choice.

#[path = "common/client_auth.rs"]
mod client_auth;
mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/server.rs"]
mod server;
#[path = "common/stepped.rs"]
mod stepped;

use client_auth::{ClientKey, Counting, Hand256, RSA_CERT, authed, client_hello, feed, required};
use server::{Buffers, Kind, client_config, credential, credentials_config, pump, server_config};
use torajs_tls::client::ClientConfig;
use torajs_tls::server::{RECOMMENDED_BUFFER_LEN, ServerConfig};
use torajs_tls::{AlertDescription, Error, NamedGroup, SignatureScheme};

const P256: SignatureScheme = SignatureScheme::EcdsaSecp256r1Sha256;
const P384: SignatureScheme = SignatureScheme::EcdsaSecp384r1Sha384;
const PSS256: SignatureScheme = SignatureScheme::RsaPssRsaeSha256;
const PSS384: SignatureScheme = SignatureScheme::RsaPssRsaeSha384;

fn client(schemes: &'static [SignatureScheme]) -> ClientConfig<'static> {
    client_config()
        .with_signature_schemes(schemes)
        .unwrap()
        .with_groups(&[NamedGroup::X25519])
        .unwrap()
}

/// The index of the credential the server chose and the scheme it
/// signed with, after a handshake the client completed.
fn chosen(
    client: ClientConfig<'static>,
    server: ServerConfig<'static>,
) -> Result<(usize, SignatureScheme), (&'static str, Error)> {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client, server);
    let result = pump(&mut c, &mut s);
    if result.is_err() {
        assert_eq!(s.error(), Some(Error::HandshakeFailure));
        assert_eq!(s.credential_index(), None);
    }
    result?;
    assert!(!s.is_handshaking() && !c.is_handshaking());
    // the client checked the chain and the CertificateVerify against the
    // end-entity key, so the chain sent belongs to the key that signed
    assert_eq!(c.peer_signature_scheme(), s.signature_scheme());
    Ok((s.credential_index().unwrap(), s.signature_scheme().unwrap()))
}

#[test]
fn a_single_credential_is_index_zero() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::Rsa));
    assert_eq!(s.credential_index(), None);
    pump(&mut c, &mut s).unwrap();
    assert_eq!(s.credential_index(), Some(0));
}

#[test]
fn the_server_order_decides() {
    let server = credentials_config(&[credential(Kind::P256, None), credential(Kind::P384, None)]);
    // the client lists P-384 first
    assert_eq!(chosen(client(&[P384, P256]), server), Ok((0, P256)));
}

#[test]
fn a_later_credential_for_another_kind_of_key() {
    let server = credentials_config(&[credential(Kind::P256, None), credential(Kind::Rsa, None)]);
    assert_eq!(chosen(client(&[PSS256]), server), Ok((1, PSS256)));
    assert_eq!(chosen(client(&[P256]), server), Ok((0, P256)));
}

#[test]
fn a_later_credential_for_another_curve() {
    // the client supports X25519 only: the ECDSA schemes name their
    // curve, so supported_groups takes no part in the choice (§4.2.3)
    let server = credentials_config(&[credential(Kind::P256, None), credential(Kind::P384, None)]);
    assert_eq!(chosen(client(&[P384]), server), Ok((1, P384)));
}

#[test]
fn a_later_credential_for_its_own_signing_schemes() {
    let server = credentials_config(&[
        credential(Kind::Rsa, Some(&[PSS384])),
        credential(Kind::Rsa, Some(&[PSS256])),
    ]);
    assert_eq!(chosen(client(&[PSS256]), server), Ok((1, PSS256)));
    assert_eq!(chosen(client(&[PSS384, PSS256]), server), Ok((0, PSS384)));
}

#[test]
fn no_credential_the_client_takes_is_a_handshake_failure() {
    let server = credentials_config(&[credential(Kind::P256, None), credential(Kind::P384, None)]);
    assert_eq!(
        chosen(client(&[PSS256]), server),
        Err((
            "client",
            Error::PeerAlert(AlertDescription::HandshakeFailure)
        ))
    );
}

#[test]
fn the_same_credential_twice() {
    let p256 = credential(Kind::P256, None);
    let server = credentials_config(&[p256, p256]);
    assert_eq!(chosen(client(&[P256]), server), Ok((0, P256)));
}

#[test]
fn chosen_again_after_a_hello_retry() {
    // the first ClientHello's share is in P-256, which the server does not
    // take
    let server = credentials_config(&[credential(Kind::P384, None), credential(Kind::Rsa, None)])
        .with_groups(&[NamedGroup::X25519])
        .unwrap();
    let client = client_config()
        .with_signature_schemes(&[PSS256])
        .unwrap()
        .with_groups(&[NamedGroup::Secp256r1, NamedGroup::X25519])
        .unwrap();
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client, server);
    pump(&mut c, &mut s).unwrap();
    assert!(s.hello_retried() && !s.is_handshaking());
    assert_eq!(s.credential_index(), Some(1));
    assert_eq!(c.peer_signature_scheme(), Some(PSS256));
}

#[test]
fn client_authentication_beside_the_choice() {
    let server = credentials_config(&[credential(Kind::P256, None), credential(Kind::Rsa, None)]);
    let v = Counting::new();
    let (mut r, mut s) = (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    );
    let mut srv = authed(server, required(&v), &mut r, &mut s);
    let (hello, sent) = client_hello(client(&[PSS256]));
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    let types: Vec<u8> = hand.server_messages.iter().map(|m| m[0]).collect();
    assert_eq!(types, [8, 13, 11, 15, 20]);
    assert_eq!(srv.credential_index(), Some(1));
    let flight = hand.second_flight(&[RSA_CERT], Some(&ClientKey::rsa()));
    feed(&mut srv, &flight).unwrap();
    assert_eq!(srv.error(), None);
    assert!(!srv.is_handshaking());
    assert_eq!(srv.signature_scheme(), Some(PSS256));
    assert_eq!(srv.peer_signature_scheme(), Some(PSS256));
}
