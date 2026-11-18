//! The server `Connection` against this crate's client, in memory: every
//! cipher suite with every kind of server key, both key exchange groups
//! with and without a `HelloRetryRequest`, ALPN, application data both
//! ways, `KeyUpdate`, the exporter and `close_notify`; then the
//! refusals that end in an alert on the other side.

mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/server.rs"]
mod server;

use conn::{drain, feed, read_all, write};
use server::{
    Buffers, Kind, client_config, drain_server, feed_server, pump, server_config, server_read,
    server_write,
};
use torajs_tls::client::KeyUpdateRequest;
use torajs_tls::{AlertDescription, CipherSuite, Error, NamedGroup, SignatureScheme};

const SUITES: [CipherSuite; 3] = [
    CipherSuite::Aes128GcmSha256,
    CipherSuite::Aes256GcmSha384,
    CipherSuite::ChaCha20Poly1305Sha256,
];

#[test]
fn every_suite_with_every_key() {
    for suite in SUITES {
        for kind in [Kind::P256, Kind::P384, Kind::Rsa] {
            let mut b = Buffers::new();
            let client = client_config()
                .with_cipher_suites(Box::leak(Box::new([suite])))
                .unwrap();
            let (mut c, mut s) = b.connect(client, server_config(kind));
            pump(&mut c, &mut s).unwrap();
            assert!(
                !c.is_handshaking() && !s.is_handshaking(),
                "{suite} {kind:?}"
            );
            assert_eq!(c.cipher_suite(), Some(suite));
            assert_eq!(s.cipher_suite(), Some(suite));
            let scheme = match kind {
                Kind::P256 => SignatureScheme::EcdsaSecp256r1Sha256,
                Kind::P384 => SignatureScheme::EcdsaSecp384r1Sha384,
                Kind::Rsa => SignatureScheme::RsaPssRsaeSha256,
            };
            assert_eq!(c.peer_signature_scheme(), Some(scheme));
            assert_eq!(s.signature_scheme(), Some(scheme));
            assert_eq!(s.key_exchange_group(), Some(NamedGroup::X25519));
            assert_eq!(s.server_name(), Some("example.com"));
            assert!(!s.hello_retried());

            write(&mut c, b"GET / HTTP/1.1\r\n\r\n");
            pump(&mut c, &mut s).unwrap();
            assert_eq!(server_read(&mut s), b"GET / HTTP/1.1\r\n\r\n");
            server_write(&mut s, b"HTTP/1.1 200 OK\r\n\r\n");
            pump(&mut c, &mut s).unwrap();
            assert_eq!(read_all(&mut c), b"HTTP/1.1 200 OK\r\n\r\n");

            let (mut a, mut z) = ([0u8; 40], [1u8; 40]);
            c.export_keying_material(b"EXPORTER-test", b"ctx", &mut a)
                .unwrap();
            s.export_keying_material(b"EXPORTER-test", b"ctx", &mut z)
                .unwrap();
            assert_eq!(a, z);

            s.close().unwrap();
            pump(&mut c, &mut s).unwrap();
            assert!(c.peer_closed());
            c.close().unwrap();
            pump(&mut c, &mut s).unwrap();
            assert!(s.peer_closed());
        }
    }
}

#[test]
fn rsa_schemes_follow_what_the_client_accepts() {
    for scheme in [
        SignatureScheme::RsaPssRsaeSha384,
        SignatureScheme::RsaPssRsaeSha512,
    ] {
        let mut b = Buffers::new();
        let client = client_config()
            .with_signature_schemes(Box::leak(Box::new([scheme])))
            .unwrap();
        let (mut c, mut s) = b.connect(client, server_config(Kind::Rsa));
        pump(&mut c, &mut s).unwrap();
        assert_eq!(c.peer_signature_scheme(), Some(scheme));
    }
    // PKCS #1 v1.5 may not sign a CertificateVerify (§4.4.3)
    let mut b = Buffers::new();
    let client = client_config()
        .with_signature_schemes(&[SignatureScheme::RsaPkcs1Sha256])
        .unwrap();
    let (mut c, mut s) = b.connect(client, server_config(Kind::Rsa));
    assert_eq!(
        pump(&mut c, &mut s),
        Err((
            "client",
            Error::PeerAlert(AlertDescription::HandshakeFailure)
        ))
    );
    assert_eq!(s.error(), Some(Error::HandshakeFailure));
}

#[test]
fn groups_with_and_without_a_retry() {
    let cases = [
        // (client groups, server groups, group, retried)
        (
            &[NamedGroup::X25519, NamedGroup::Secp256r1][..],
            &[NamedGroup::X25519][..],
            NamedGroup::X25519,
            false,
        ),
        (
            &[NamedGroup::Secp256r1, NamedGroup::X25519],
            &[NamedGroup::X25519, NamedGroup::Secp256r1],
            NamedGroup::Secp256r1,
            false,
        ),
        (
            &[NamedGroup::X25519, NamedGroup::Secp256r1],
            &[NamedGroup::Secp256r1],
            NamedGroup::Secp256r1,
            true,
        ),
        (
            &[NamedGroup::Secp256r1, NamedGroup::X25519],
            &[NamedGroup::X25519],
            NamedGroup::X25519,
            true,
        ),
        (
            &[NamedGroup::X25519, NamedGroup::Secp384r1],
            &[NamedGroup::Secp384r1],
            NamedGroup::Secp384r1,
            true,
        ),
    ];
    for compat in [true, false] {
        for (client_groups, server_groups, group, retried) in cases {
            for suite in [CipherSuite::Aes128GcmSha256, CipherSuite::Aes256GcmSha384] {
                let mut b = Buffers::new();
                let client = client_config()
                    .with_groups(client_groups)
                    .unwrap()
                    .with_cipher_suites(Box::leak(Box::new([suite])))
                    .unwrap()
                    .with_middlebox_compatibility(compat);
                let server = server_config(Kind::P256)
                    .with_groups(server_groups)
                    .unwrap();
                let (mut c, mut s) = b.connect(client, server);
                pump(&mut c, &mut s).unwrap();
                assert!(!s.is_handshaking(), "{group} {compat}");
                assert_eq!(
                    (c.key_exchange_group(), c.hello_retried()),
                    (Some(group), retried)
                );
                assert_eq!(
                    (s.key_exchange_group(), s.hello_retried()),
                    (Some(group), retried)
                );
                write(&mut c, b"ping");
                pump(&mut c, &mut s).unwrap();
                assert_eq!(server_read(&mut s), b"ping");
            }
        }
    }
}

#[test]
fn server_preferences_decide() {
    let mut b = Buffers::new();
    let client = client_config()
        .with_alpn(&[b"http/1.1", b"h2"])
        .unwrap()
        .with_cipher_suites(&[
            CipherSuite::Aes128GcmSha256,
            CipherSuite::ChaCha20Poly1305Sha256,
        ])
        .unwrap();
    let server = server_config(Kind::P256)
        .with_alpn(&[b"h2", b"http/1.1"])
        .unwrap()
        .with_cipher_suites(&[
            CipherSuite::ChaCha20Poly1305Sha256,
            CipherSuite::Aes128GcmSha256,
        ])
        .unwrap();
    let (mut c, mut s) = b.connect(client, server);
    pump(&mut c, &mut s).unwrap();
    assert_eq!(c.alpn(), Some(&b"h2"[..]));
    assert_eq!(s.alpn(), Some(&b"h2"[..]));
    assert_eq!(c.cipher_suite(), Some(CipherSuite::ChaCha20Poly1305Sha256));

    // a client without ALPN gets none
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(
        client_config(),
        server_config(Kind::P256).with_alpn(&[b"h2"]).unwrap(),
    );
    pump(&mut c, &mut s).unwrap();
    assert_eq!((c.alpn(), s.alpn()), (None, None));
}

#[test]
fn large_data_and_key_updates_both_ways() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::P256));
    pump(&mut c, &mut s).unwrap();
    let data: Vec<u8> = (0..100_000u32).map(|i| i as u8).collect();
    for round in 0..3 {
        if round == 1 {
            c.key_update(KeyUpdateRequest::Requested).unwrap();
        }
        if round == 2 {
            s.key_update(KeyUpdateRequest::Requested).unwrap();
        }
        let (mut got_s, mut got_c) = (Vec::new(), Vec::new());
        let (mut to_s, mut to_c) = (&data[..], &data[..]);
        while got_s.len() < data.len() || got_c.len() < data.len() {
            if !to_s.is_empty() {
                let room = c.write_plain().unwrap();
                let n = room.len().min(to_s.len());
                room[..n].copy_from_slice(&to_s[..n]);
                c.encrypt_in_place(n).unwrap();
                to_s = &to_s[n..];
            }
            if !to_c.is_empty() {
                let room = s.write_plain().unwrap();
                let n = room.len().min(to_c.len());
                room[..n].copy_from_slice(&to_c[..n]);
                s.encrypt_in_place(n).unwrap();
                to_c = &to_c[n..];
            }
            pump(&mut c, &mut s).unwrap();
            got_s.extend(server_read(&mut s));
            got_c.extend(read_all(&mut c));
            pump(&mut c, &mut s).unwrap();
        }
        assert_eq!(got_s, data, "round {round}");
        assert_eq!(got_c, data, "round {round}");
    }
}

#[test]
fn refusals_reach_the_client_as_alerts() {
    // no cipher suite in common
    let mut b = Buffers::new();
    let client = client_config()
        .with_cipher_suites(&[CipherSuite::Aes128GcmSha256])
        .unwrap();
    let server = server_config(Kind::P256)
        .with_cipher_suites(&[CipherSuite::Aes256GcmSha384])
        .unwrap();
    let (mut c, mut s) = b.connect(client, server);
    assert_eq!(
        pump(&mut c, &mut s),
        Err((
            "client",
            Error::PeerAlert(AlertDescription::HandshakeFailure)
        ))
    );
    assert_eq!(s.error(), Some(Error::HandshakeFailure));

    // no group in common
    let mut b = Buffers::new();
    let client = client_config().with_groups(&[NamedGroup::X25519]).unwrap();
    let server = server_config(Kind::P256)
        .with_groups(&[NamedGroup::Secp384r1])
        .unwrap();
    let (mut c, mut s) = b.connect(client, server);
    assert_eq!(
        pump(&mut c, &mut s),
        Err((
            "client",
            Error::PeerAlert(AlertDescription::HandshakeFailure)
        ))
    );

    // no ALPN protocol in common (RFC 7301 §3.2)
    let mut b = Buffers::new();
    let client = client_config().with_alpn(&[b"h2"]).unwrap();
    let server = server_config(Kind::P256).with_alpn(&[b"http/1.1"]).unwrap();
    let (mut c, mut s) = b.connect(client, server);
    assert_eq!(
        pump(&mut c, &mut s),
        Err((
            "client",
            Error::PeerAlert(AlertDescription::NoApplicationProtocol)
        ))
    );
    assert_eq!(s.error(), Some(Error::NoApplicationProtocol));
}

#[test]
fn a_tampered_client_record_is_refused_with_bad_record_mac() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::P256));
    pump(&mut c, &mut s).unwrap();
    write(&mut c, b"secret");
    let mut record = c.send_buf().to_vec();
    c.send_ack(record.len()).unwrap();
    let last = record.len() - 1;
    record[last] ^= 1;
    s.recv_buf()[..record.len()].copy_from_slice(&record);
    assert_eq!(s.recv_ack(record.len()), Err(Error::BadRecordMac));
    // the alert goes out under the server's application key
    assert_eq!(
        pump(&mut c, &mut s),
        Err(("client", Error::PeerAlert(AlertDescription::BadRecordMac)))
    );
    assert!(s.read_plain().is_empty() && s.recv_buf().is_empty());
}

/// The length of the record at the start of `bytes`, header included.
fn record_len(bytes: &[u8]) -> usize {
    5 + usize::from(u16::from_be_bytes([bytes[3], bytes[4]]))
}

#[test]
fn the_dummy_change_cipher_spec_follows_the_first_server_message() {
    const CCS: [u8; 6] = [20, 3, 3, 0, 1, 1];
    // with and without a legacy_session_id (§D.4), with and without a
    // HelloRetryRequest; the client drops it either way (§5)
    for compat in [true, false] {
        for retry in [false, true] {
            let mut b = Buffers::new();
            let client = client_config()
                .with_groups(&[NamedGroup::X25519, NamedGroup::Secp256r1])
                .unwrap()
                .with_middlebox_compatibility(compat);
            let mut server = server_config(Kind::P256);
            if retry {
                server = server.with_groups(&[NamedGroup::Secp256r1]).unwrap();
            }
            let (mut c, mut s) = b.connect(client, server);
            feed_server(&mut s, &drain(&mut c)).unwrap();
            let out = drain_server(&mut s);
            let first = record_len(&out);
            assert_eq!(out[0], 22, "{compat} {retry}");
            assert_eq!(out[first..first + 6], CCS, "{compat} {retry}");
            feed(&mut c, &out).unwrap();
            if retry {
                // only once: the ServerHello is followed by the protected
                // records
                feed_server(&mut s, &drain(&mut c)).unwrap();
                let out = drain_server(&mut s);
                let first = record_len(&out);
                assert_eq!((out[0], out[first]), (22, 23), "{compat}");
                feed(&mut c, &out).unwrap();
            }
            pump(&mut c, &mut s).unwrap();
            assert!(!c.is_handshaking() && !s.is_handshaking());
            assert_eq!(c.hello_retried(), retry);
        }
    }
}
