//! The scheme a server signs its `CertificateVerify` with: by default
//! the first of the key's schemes the client lists, whatever the
//! client's order; with `with_signing_schemes`, the first of the
//! server's list that the key signs with and the client lists, before
//! and after a `HelloRetryRequest`; and `handshake_failure` when there is
//! none (§4.1.1, §4.4.3).

#[path = "common/server.rs"]
mod server;

use server::{Buffers, Kind, client_config, pump, server_config};
use torajs_tls::{AlertDescription, Error, NamedGroup, SignatureScheme};

const PSS: [SignatureScheme; 3] = [
    SignatureScheme::RsaPssRsaeSha512,
    SignatureScheme::RsaPssRsaeSha384,
    SignatureScheme::RsaPssRsaeSha256,
];

const X25519: &[NamedGroup] = &[NamedGroup::X25519];

/// The scheme both sides agree on when the client lists `client` and
/// the server has a key of `kind` and, if given, the `signing` list.
fn agreed(
    client: &'static [SignatureScheme],
    kind: Kind,
    signing: Option<&'static [SignatureScheme]>,
) -> Result<SignatureScheme, (&'static str, Error)> {
    let mut b = Buffers::new();
    let client = client_config()
        .with_signature_schemes(client)
        .unwrap()
        .with_groups(X25519)
        .unwrap();
    let mut server = server_config(kind);
    if let Some(schemes) = signing {
        server = server.with_signing_schemes(schemes).unwrap();
    }
    let (mut c, mut s) = b.connect(client, server);
    let result = pump(&mut c, &mut s);
    if result.is_err() {
        assert_eq!(s.error(), Some(Error::HandshakeFailure));
    }
    result?;
    assert!(!s.is_handshaking());
    assert_eq!(c.peer_signature_scheme(), s.signature_scheme());
    Ok(s.signature_scheme().unwrap())
}

#[test]
fn by_default_the_server_order_decides() {
    // the client lists SHA-512 first; the server's own order puts SHA-256
    // first
    assert_eq!(
        agreed(&PSS, Kind::Rsa, None),
        Ok(SignatureScheme::RsaPssRsaeSha256)
    );
    assert_eq!(
        agreed(SignatureScheme::DEFAULT, Kind::P256, None),
        Ok(SignatureScheme::EcdsaSecp256r1Sha256)
    );
    assert_eq!(
        agreed(SignatureScheme::DEFAULT, Kind::P384, None),
        Ok(SignatureScheme::EcdsaSecp384r1Sha384)
    );
}

#[test]
fn the_signing_schemes_decide_in_their_order() {
    let prefs: &[SignatureScheme] = &[
        SignatureScheme::EcdsaSecp384r1Sha384,
        SignatureScheme::RsaPssRsaeSha384,
        SignatureScheme::RsaPssRsaeSha256,
    ];
    // the P-384 scheme is skipped: the RSA key does not sign with it
    assert_eq!(
        agreed(SignatureScheme::DEFAULT, Kind::Rsa, Some(prefs)),
        Ok(SignatureScheme::RsaPssRsaeSha384)
    );
    // the SHA-384 scheme is skipped: the client does not list it
    assert_eq!(
        agreed(&[SignatureScheme::RsaPssRsaeSha256], Kind::Rsa, Some(prefs)),
        Ok(SignatureScheme::RsaPssRsaeSha256)
    );
    assert_eq!(
        agreed(SignatureScheme::DEFAULT, Kind::P384, Some(prefs)),
        Ok(SignatureScheme::EcdsaSecp384r1Sha384)
    );
}

#[test]
fn the_signing_schemes_hold_after_a_hello_retry() {
    // the first ClientHello carries a P-256 share, which the server does
    // not accept
    let server = server_config(Kind::Rsa)
        .with_groups(X25519)
        .unwrap()
        .with_signing_schemes(&[SignatureScheme::RsaPssRsaeSha512])
        .unwrap();
    let client = client_config()
        .with_groups(&[NamedGroup::Secp256r1, NamedGroup::X25519])
        .unwrap();
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client, server);
    pump(&mut c, &mut s).unwrap();
    assert!(s.hello_retried() && !s.is_handshaking());
    assert_eq!(
        s.signature_scheme(),
        Some(SignatureScheme::RsaPssRsaeSha512)
    );
    assert_eq!(
        c.peer_signature_scheme(),
        Some(SignatureScheme::RsaPssRsaeSha512)
    );
}

#[test]
fn no_scheme_both_sides_take_is_a_handshake_failure() {
    let refused = Err((
        "client",
        Error::PeerAlert(AlertDescription::HandshakeFailure),
    ));
    // the key signs with none of them: PKCS #1 v1.5 may not sign a
    // CertificateVerify (§4.4.3)
    assert_eq!(
        agreed(
            SignatureScheme::DEFAULT,
            Kind::Rsa,
            Some(&[SignatureScheme::RsaPkcs1Sha256])
        ),
        refused
    );
    assert_eq!(
        agreed(
            SignatureScheme::DEFAULT,
            Kind::P384,
            Some(&[SignatureScheme::EcdsaSecp256r1Sha256])
        ),
        refused
    );
    // the client lists none of them
    assert_eq!(
        agreed(
            &[SignatureScheme::RsaPssRsaeSha256],
            Kind::Rsa,
            Some(&[SignatureScheme::RsaPssRsaeSha512])
        ),
        refused
    );
}
