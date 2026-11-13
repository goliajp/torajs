//! The `ServerHello` of RFC 8448 §3, parsed and answered up to the
//! handshake traffic secrets, and every check on a `ServerHello`, each
//! with the alert RFC 8446 names for it.

// the trace data is shared with other test crates; this one uses part of it
#![allow(dead_code)]

mod common;

use common::{Ext, Script, hex, hex_array, join_typed, split};
use torajs_crypto::sha2::Sha256;
use torajs_tls::client::{ClientConfig, ClientHello, DnsName, ServerHello, ServerHelloMessage};
use torajs_tls::key_schedule::{EarlySecret, Suite, Transcript};
use torajs_tls::{AlertDescription, CipherSuite, Error, NamedGroup};

include!("data/rfc8448_s3.rs");
include!("data/rfc8448_s3_keys.rs");

const CLIENT_RANDOM: &str = "cb34ecb1e78163ba1c38c6dacb196a6dffa21a8d9912ec18a2ef6283024dece7";
const CLIENT_X25519_PRIVATE: &str =
    "49af42ba7f7994852d713ef2784bcbcaa7911de26adc5642cb634540e7ea5005";
const SERVER_RANDOM: &str = "a6af06a4121860dc5e6e60249cd34c95930c8ac5cb1434dac155772ed3e26928";
const SERVER_X25519_PUBLIC: &str =
    "c9828876112095fe66762bdbf7c672e156d6cc253b833df1dd69b1b04e751f0f";

fn trace_hello(compat: bool) -> ClientHello<'static> {
    let config = ClientConfig::new()
        .with_server_name(DnsName::new("server").unwrap())
        .with_middlebox_compatibility(compat);
    let session_id: &[u8] = if compat { &[0x77; 32] } else { &[] };
    let mut entropy = Script::new(&[
        &hex(CLIENT_RANDOM),
        session_id,
        &hex(CLIENT_X25519_PRIVATE),
        &[0x5e; 32],
    ]);
    ClientHello::new(config, &mut entropy).unwrap()
}

fn parse_server_hello(message: &[u8]) -> ServerHello<'_> {
    match ServerHelloMessage::parse(message).unwrap() {
        ServerHelloMessage::ServerHello(sh) => sh,
        other => panic!("{other:?}"),
    }
}

#[test]
fn rfc8448_server_hello_and_handshake_secrets() {
    let message = hex(SERVER_HELLO_PAYLOAD);
    let sh = parse_server_hello(&message);
    assert_eq!(sh.random(), &hex_array(SERVER_RANDOM));
    assert_eq!(sh.legacy_session_id_echo(), b"");
    assert_eq!(sh.cipher_suite(), CipherSuite::Aes128GcmSha256);
    assert_eq!(sh.key_share().group(), NamedGroup::X25519);
    assert_eq!(sh.key_share().key_exchange(), hex(SERVER_X25519_PUBLIC));

    let hello = trace_hello(false);
    let shared = hello.agree(&sh).unwrap();
    assert_eq!(shared.as_bytes(), hex_array::<32>(ECDHE_SHARED_SECRET));
    assert_eq!(format!("{shared:?}"), "SharedSecret { .. }");

    // the transcript over the trace's own ClientHello, which carries
    // offers this crate does not make
    let mut transcript = Transcript::<Sha256>::new();
    transcript.update(&hex(CLIENT_HELLO_PAYLOAD));
    transcript.update(&message);
    let hello_hash = transcript.hash();
    assert_eq!(hello_hash, hex_array(HELLO_HASH));

    let hs = EarlySecret::<Sha256>::new().into_handshake_secret(shared.as_bytes());
    assert_eq!(hs.as_bytes(), hex(HANDSHAKE_SECRET));
    let client = hs.client_handshake_traffic_secret(&hello_hash);
    let server = hs.server_handshake_traffic_secret(&hello_hash);
    assert_eq!(client.as_bytes(), hex(CLIENT_HS_TRAFFIC));
    assert_eq!(server.as_bytes(), hex(SERVER_HS_TRAFFIC));
    let suite = Suite::<Sha256>::from_cipher_suite(sh.cipher_suite()).unwrap();
    let server_key = server.traffic_key(suite);
    assert_eq!(server_key.key(), hex(SERVER_HS_KEY));
    assert_eq!(server_key.iv(), &hex_array(SERVER_HS_IV));
    let client_key = client.traffic_key(suite);
    assert_eq!(client_key.key(), hex(CLIENT_HS_KEY));
    assert_eq!(client_key.iv(), &hex_array(CLIENT_HS_IV));
}

/// The trace's `ServerHello`, split into the part before the extensions
/// and the extensions, to be changed one field at a time.
fn trace_parts() -> (Vec<u8>, Vec<Ext>) {
    split(&hex(SERVER_HELLO_PAYLOAD))
}

fn with_head(change: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let (mut head, exts) = trace_parts();
    change(&mut head);
    join_typed(2, &head, &exts)
}

fn with_exts(change: impl FnOnce(&mut Vec<Ext>)) -> Vec<u8> {
    let (head, mut exts) = trace_parts();
    change(&mut exts);
    join_typed(2, &head, &exts)
}

#[track_caller]
fn refused(message: &[u8], error: Error, alert: AlertDescription) {
    assert_eq!(ServerHelloMessage::parse(message), Err(error));
    assert_eq!(error.alert(), Some(alert));
}

const SUPPORTED_VERSIONS: u16 = 0x002b;
const KEY_SHARE: u16 = 0x0033;

#[test]
fn the_trace_survives_split_and_join() {
    assert_eq!(with_exts(|_| {}), hex(SERVER_HELLO_PAYLOAD));
}

#[test]
fn messages_of_other_types_are_unexpected() {
    let mut message = hex(SERVER_HELLO_PAYLOAD);
    message[0] = 1;
    refused(
        &message,
        Error::UnexpectedMessage,
        AlertDescription::UnexpectedMessage,
    );
}

#[test]
fn malformed_messages_are_decode_errors() {
    let message = hex(SERVER_HELLO_PAYLOAD);
    for n in 0..message.len() {
        assert!(ServerHelloMessage::parse(&message[..n]).is_err(), "{n}");
    }
    // one byte past the announced length
    let mut long = message.clone();
    long.push(0);
    refused(&long, Error::DecodeError, AlertDescription::DecodeError);
    // a body one byte longer than its extensions
    let mut trailing = message.clone();
    trailing.push(0);
    trailing[3] += 1;
    refused(&trailing, Error::DecodeError, AlertDescription::DecodeError);
    // legacy_session_id_echo<0..32>
    let long_echo = with_head(|h| {
        h[34] = 33;
        h.splice(35..35, [0; 33]);
    });
    refused(
        &long_echo,
        Error::DecodeError,
        AlertDescription::DecodeError,
    );
    // supported_versions with a trailing byte, an empty key_exchange
    let bad_versions = with_exts(|e| e[1].1.push(0));
    refused(
        &bad_versions,
        Error::DecodeError,
        AlertDescription::DecodeError,
    );
    let empty_share = with_exts(|e| e[0].1 = hex("001d 0000"));
    refused(
        &empty_share,
        Error::DecodeError,
        AlertDescription::DecodeError,
    );
}

#[test]
fn older_versions_are_refused_for_their_version() {
    let tls12 = with_exts(|e| e.retain(|(t, _)| *t != SUPPORTED_VERSIONS));
    refused(
        &tls12,
        Error::ProtocolVersion,
        AlertDescription::ProtocolVersion,
    );
    // extensions a TLS 1.2 server may send do not change the verdict
    let reneg = with_exts(|e| *e = vec![(0xff01, vec![0])]);
    refused(
        &reneg,
        Error::ProtocolVersion,
        AlertDescription::ProtocolVersion,
    );
    // a TLS 1.2 ServerHello may have no extension block at all
    let (head, _) = trace_parts();
    let mut bare = vec![2, 0, 0, head.len() as u8];
    bare.extend_from_slice(&head);
    refused(
        &bare,
        Error::ProtocolVersion,
        AlertDescription::ProtocolVersion,
    );
}

#[test]
fn the_downgrade_sentinels_are_illegal_parameters() {
    for last in [1u8, 0] {
        let message = with_head(|h| {
            h[2 + 24..2 + 32].copy_from_slice(b"DOWNGRD\0");
            h[2 + 31] = last;
        });
        let message = {
            let (head, mut exts) = split(&message);
            exts.retain(|(t, _)| *t != SUPPORTED_VERSIONS);
            join_typed(2, &head, &exts)
        };
        refused(
            &message,
            Error::Downgrade,
            AlertDescription::IllegalParameter,
        );
    }
    // the sentinel in a TLS 1.3 ServerHello means nothing
    let tls13 = with_head(|h| h[2 + 24..2 + 32].copy_from_slice(b"DOWNGRD\x01"));
    assert!(ServerHelloMessage::parse(&tls13).is_ok());
}

#[test]
fn version_fields_other_than_tls13_are_illegal_parameters() {
    for version in ["0303", "0302", "7f1c", "0305"] {
        let message = with_exts(|e| e[1].1 = hex(version));
        refused(
            &message,
            Error::IllegalParameter,
            AlertDescription::IllegalParameter,
        );
    }
}

#[test]
fn legacy_version_is_ignored_once_supported_versions_names_tls13() {
    for legacy in [[3u8, 4], [3, 1], [3, 2]] {
        let message = with_head(|h| h[..2].copy_from_slice(&legacy));
        assert!(ServerHelloMessage::parse(&message).is_ok(), "{legacy:?}");
    }
}

#[test]
fn compression_and_unknown_fields_are_illegal_parameters() {
    let compressed = with_head(|h| *h.last_mut().unwrap() = 1);
    refused(
        &compressed,
        Error::IllegalParameter,
        AlertDescription::IllegalParameter,
    );
    // TLS_AES_128_CCM_SHA256, never offered by this crate
    let ccm = with_head(|h| h[35..37].copy_from_slice(&[0x13, 0x04]));
    refused(
        &ccm,
        Error::IllegalParameter,
        AlertDescription::IllegalParameter,
    );
    // secp521r1, never offered by this crate
    let p521 = with_exts(|e| e[0].1[..2].copy_from_slice(&[0x00, 0x19]));
    refused(
        &p521,
        Error::IllegalParameter,
        AlertDescription::IllegalParameter,
    );
}

#[test]
fn extensions_are_checked_against_the_message() {
    // pre_shared_key: allowed in a ServerHello, but never offered
    let psk = with_exts(|e| e.push((0x0029, hex("0000"))));
    refused(
        &psk,
        Error::UnsupportedExtension,
        AlertDescription::UnsupportedExtension,
    );
    // an extension the client never sends
    for ty in [0xff01u16, 0x0017, 0x002a, 0xfe0d] {
        let unknown = with_exts(|e| e.insert(1, (ty, vec![])));
        refused(
            &unknown,
            Error::UnsupportedExtension,
            AlertDescription::UnsupportedExtension,
        );
    }
    // sent by the client, answered elsewhere: server_name,
    // supported_groups, signature_algorithms, ALPN, record_size_limit;
    // and cookie, which belongs in a HelloRetryRequest
    for ty in [0x0000u16, 0x000a, 0x000d, 0x0010, 0x001c, 0x002c] {
        let misplaced = with_exts(|e| e.push((ty, vec![])));
        refused(
            &misplaced,
            Error::IllegalParameter,
            AlertDescription::IllegalParameter,
        );
    }
    for ty in [KEY_SHARE, SUPPORTED_VERSIONS] {
        let twice = with_exts(|e| {
            let copy = e.iter().find(|(t, _)| *t == ty).unwrap().clone();
            e.push(copy);
        });
        refused(
            &twice,
            Error::IllegalParameter,
            AlertDescription::IllegalParameter,
        );
    }
    let no_share = with_exts(|e| e.retain(|(t, _)| *t != KEY_SHARE));
    refused(
        &no_share,
        Error::MissingExtension,
        AlertDescription::MissingExtension,
    );
}

#[track_caller]
fn disagrees(hello: &ClientHello<'_>, message: &[u8]) {
    let err = hello.agree(&parse_server_hello(message)).unwrap_err();
    assert_eq!(err, Error::IllegalParameter);
    assert_eq!(err.alert(), Some(AlertDescription::IllegalParameter));
}

#[test]
fn the_server_hello_must_answer_this_client_hello() {
    let hello = trace_hello(false);
    // an echo of a session id that was not sent
    let echo = with_head(|h| {
        h[34] = 32;
        h.splice(35..35, [0x77; 32]);
    });
    disagrees(&hello, &echo);
    // with the compatibility mode, the echo must be the id sent
    let compat = trace_hello(true);
    assert!(compat.agree(&parse_server_hello(&echo)).is_ok());
    disagrees(&compat, &hex(SERVER_HELLO_PAYLOAD));
    let other = with_head(|h| {
        h[34] = 32;
        h.splice(35..35, [0x78; 32]);
    });
    disagrees(&compat, &other);

    // a suite this configuration did not offer
    let config = ClientConfig::new()
        .with_middlebox_compatibility(false)
        .with_cipher_suites(&[CipherSuite::ChaCha20Poly1305Sha256])
        .unwrap();
    let chacha_only = ClientHello::new(config, &mut Script::new(&[&[0x44; 128]])).unwrap();
    disagrees(&chacha_only, &hex(SERVER_HELLO_PAYLOAD));

    // a P-256 share where the client offered only an X25519 one
    let mut p256_share = hex("0017 0041 04");
    p256_share.extend_from_slice(&[0x11; 64]);
    disagrees(&hello, &with_exts(|e| e[0].1 = p256_share));
}

#[test]
fn bad_x25519_values_are_illegal_parameters() {
    let hello = trace_hello(false);
    for value in [hex("00"), vec![9; 31], vec![9; 33], vec![9; 65]] {
        let mut share = hex("001d");
        share.extend_from_slice(&(value.len() as u16).to_be_bytes());
        share.extend_from_slice(&value);
        disagrees(&hello, &with_exts(|e| e[0].1 = share));
    }
    // points of low order give an all-zero secret (RFC 7748 §6.1)
    let low_order = [[0u8; 32], {
        let mut one = [0u8; 32];
        one[0] = 1;
        one
    }];
    for point in low_order {
        let mut share = hex("001d 0020");
        share.extend_from_slice(&point);
        disagrees(&hello, &with_exts(|e| e[0].1 = share));
    }
}

#[test]
fn errors_map_to_their_alerts_and_names() {
    let expected = [
        (
            Error::UnexpectedMessage,
            AlertDescription::UnexpectedMessage,
        ),
        (Error::IllegalParameter, AlertDescription::IllegalParameter),
        (Error::Downgrade, AlertDescription::IllegalParameter),
        (
            Error::UnsupportedExtension,
            AlertDescription::UnsupportedExtension,
        ),
        (Error::MissingExtension, AlertDescription::MissingExtension),
        (Error::ProtocolVersion, AlertDescription::ProtocolVersion),
    ];
    for (error, alert) in expected {
        assert_eq!(error.alert(), Some(alert), "{error:?}");
        assert!(!error.to_string().is_empty());
    }
}

#[test]
fn public_types_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<ServerHelloMessage<'static>>();
    check::<ServerHello<'static>>();
    check::<torajs_tls::client::HelloRetryRequest<'static>>();
    check::<torajs_tls::client::SharedSecret>();
    check::<Transcript<Sha256>>();
}
